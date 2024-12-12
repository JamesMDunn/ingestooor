use std::{collections::HashMap, time::Duration};

use anyhow::{Context, Result};
use clickhouse::{inserter::Inserter, Row};
use deadpool_postgres::{Config, GenericClient, Object, Pool, Runtime, Transaction};
use itertools::Itertools;
use metrics_cloudwatch::metrics;
use step_ingestooor_sdk::dooot::{
    AccountMetadata, ClickhouseDoootTrait, Dooot, DoootTrait, NativeStakeEventDooot,
};
use strum::IntoEnumIterator;
use tokio::time::sleep;
use tokio_postgres::{types::ToSql, NoTls};

const DEADLOCK_ERR_CODE: &str = "40P01";

#[derive(Clone)]
pub struct PGDataWriter {
    connection_pool: Pool,
    deadlock_retries: u8,
}

impl PGDataWriter {
    pub async fn new(config: Config, deadlock_retries: u8) -> Result<Self> {
        let connection_pool = config.create_pool(Some(Runtime::Tokio1), NoTls)?;

        Ok(Self {
            connection_pool,
            deadlock_retries,
        })
    }

    /// Writes an array of a single dooot to the database without transactions or retires
    /// The dooot insert proc will be picked up by the first item in the vector
    #[allow(dead_code)]
    pub async fn write_single_type_no_tx_no_retry(
        &self,
        dooots: &Vec<impl DoootTrait + ToSql + Sync>,
    ) -> Result<()> {
        let proc_name = dooots
            .first()
            .context("No dooot found??")?
            .get_proc_name()
            .context("dooots cannot be empty")?;
        let client = self.connection_pool.get().await?;
        let stmt_string = format!("call {}($1)", proc_name);
        let statement = client.prepare_cached(&stmt_string).await?;
        client.execute(&statement, &[dooots]).await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn write_many_no_tx_no_retry(
        &self,
        dooots: &[impl DoootTrait + ToSql + Sync],
    ) -> Result<()> {
        //group the dooots by proc name and put in vec so they're Sync
        let dooot_groups = dooots.iter().group_by(|s| s.get_proc_name());
        let dooot_groups: Vec<(Option<&str>, Vec<_>)> = dooot_groups
            .into_iter()
            .map(|(k, v)| (k, v.collect::<Vec<_>>()))
            .collect_vec();

        //grab a client from the pool and start a tx
        let client = self.connection_pool.get().await?;

        //loop through each type
        for dooot_group in dooot_groups.into_iter() {
            let Some(proc_name) = dooot_group.0 else {
                continue;
            };
            let dooots = dooot_group.1;
            let stmt_string = format!("call {}($1)", proc_name);

            log::debug!("writing {} dooots for proc {}", dooots.len(), proc_name);

            //prepare the statement or get from cache
            let statement = client.prepare_cached(&stmt_string).await?;
            client.execute(&statement, &[&dooots]).await?;
        }
        Ok(())
    }

    pub async fn write_many(&self, dooots: &[impl DoootTrait + ToSql + Sync]) -> Result<()> {
        //group the dooots by proc name
        let dooot_groups = dooots.iter().group_by(|s| s.get_proc_name());
        let dooot_groups: Vec<(Option<&str>, Vec<_>)> = dooot_groups
            .into_iter()
            .map(|(k, v)| (k, v.collect::<Vec<_>>()))
            .collect_vec();

        //grab a client from the pool and start a tx
        let mut client = self.connection_pool.get().await?;
        let mut transaction: Transaction;

        let mut remaining_retries = self.deadlock_retries;

        'outer: loop {
            transaction = client.transaction().await?;
            //loop through each type
            for dooot_group in dooot_groups.iter() {
                let Some(proc_name) = dooot_group.0 else {
                    continue;
                };
                let dooots = &dooot_group.1;
                let stmt_string = format!("call {}($1)", proc_name);

                log::debug!("writing {} dooots for proc {}", dooots.len(), proc_name);

                //prepare the statement or get from cache
                let statement = transaction.prepare_cached(&stmt_string).await?;
                match transaction.execute(&statement, &[&dooots]).await {
                    Ok(_) => {
                        metrics::counter!("WriteSuccess", dooots.len() as u64, "Proc" => proc_name);
                    }
                    Err(e)
                        if remaining_retries > 0
                            && e.as_db_error()
                                .map_or(false, |a| a.code().code() == DEADLOCK_ERR_CODE) =>
                    {
                        log::warn!("deadlock detected, retrying {} times", remaining_retries);
                        //rollback the tx
                        transaction.rollback().await?;
                        //decrement retries
                        remaining_retries -= 1;

                        //sleep for random amount of time between 5 and 68 ms
                        let wait_time = (rand::random::<u8>() / 4 + 5).into();
                        sleep(Duration::from_millis(wait_time)).await;

                        //start the loop over
                        continue 'outer;
                    }
                    Err(e) => {
                        log::error!(
                            "error writing {} dooots for proc {}: {:?}",
                            dooots.len(),
                            proc_name,
                            e,
                        );
                        metrics::counter!("WriteFailure", dooots.len() as u64, "Proc" => proc_name);
                        transaction.rollback().await?;
                        return Err(e.into());
                    }
                }
            }
            //all dooot groups wrote successfully so don't loop again
            break;
        }

        transaction.commit().await?;
        Ok(())
    }
}

// this is used in state init crate so marking as dead_code here
#[allow(dead_code)]
#[derive(Clone)]
pub struct DataReader {
    connection_pool: Pool,
}

#[allow(dead_code)]
impl DataReader {
    pub async fn new(config: Config) -> Result<Self> {
        let connection_pool = config.create_pool(Some(Runtime::Tokio1), NoTls)?;

        Ok(Self { connection_pool })
    }

    pub async fn get(&self) -> Result<Object> {
        let client = self.connection_pool.get().await?;
        Ok(client)
    }
}

pub struct ClickhouseDataWriter {
    connection: clickhouse::Client,
    /// K = dooot name, V = inserter
    inserters: HashMap<String, WrappedInserter<Box<dyn ClickhouseDoootTrait>>>,
}

impl ClickhouseDataWriter {
    pub fn new(connection: clickhouse::Client) -> Result<Self> {
        let ch_list = Dooot::iter();

        let mut inserters = HashMap::new();
        for dooot in ch_list {
            let Some(table_name) = dooot.get_table_name() else {
                continue;
            };
            let Some(queue_name) = dooot.get_queue_name() else {
                continue;
            };
            let dooot_name = dooot.get_dooot_name();

            let inserter = connection.inserter(table_name)?;
            let wrapped_inserter = WrappedInserter {
                inserter,
                amqp_consumer: None,
                table_name: table_name.to_string(),
                queue_name: queue_name.to_string(),
            };
            inserters.insert(dooot_name.to_string(), wrapped_inserter);
        }

        let account_metadata = connection.inserter::<AccountMetadata>("account_metadata")?;

        Ok(Self {
            connection,
            inserters,
        })
    }
}

pub struct WrappedInserter<T> {
    inserter: clickhouse::inserter::Inserter<T>,
    table_name: String,
    queue_name: String,
    amqp_consumer: Option<lapin::Consumer>,
}
