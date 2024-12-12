use std::time::Duration;

use anyhow::{Context, Result};
use clickhouse::Row;
use deadpool_postgres::{Config, GenericClient, Object, Pool, Runtime, Transaction};
use futures::StreamExt;
use itertools::Itertools;
use lapin::{
    options::{BasicAckOptions, BasicConsumeOptions, BasicNackOptions},
    types::FieldTable,
};
use metrics_cloudwatch::metrics;
use serde::{de::DeserializeOwned, Serialize};
use step_ingestooor_sdk::dooot::{ClickhouseDoootTrait, DoootTrait};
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

/// Lives on main thread
pub struct ClickhouseDataWriter {
    pub connection: clickhouse::Client,
}

impl ClickhouseDataWriter {
    // pub fn new(connection: clickhouse::Client) {}

    pub fn make_inserter_task<
        T: Row + ClickhouseDoootTrait + Serialize + DeserializeOwned + Send + 'static,
    >(
        &self,
        amqp_channel: lapin::Channel,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let def = T::default();
        let table_name = def.get_table_name().context("table name not found")?;
        let queue_name = def.get_queue_name().context("queue name not found")?;
        let flush_ms = def.get_flush_ms();
        let mut inserter = self
            .connection
            .inserter::<T>(table_name)?
            .with_period(Some(Duration::from_millis(flush_ms)));
        let inserter_task = tokio::spawn(async move {
            let consumer_tag = format!("inserter-{}", queue_name);
            let mut consumer = amqp_channel
                .basic_consume(
                    queue_name,
                    &consumer_tag,
                    BasicConsumeOptions::default(),
                    FieldTable::default(),
                )
                .await
                .unwrap();
            while let Some(delivery) = consumer.next().await {
                match delivery {
                    Ok(delivery) => {
                        let parsed_dooots: Result<Vec<T>, _> = delivery
                            .data
                            .split(|b| *b == b'\n')
                            .map(|d| serde_json::from_slice::<T>(d))
                            .collect();

                        match parsed_dooots {
                            Ok(pd) => {
                                // Stream to the inserter, and commit
                                for dooot in pd.into_iter() {
                                    inserter.write(&dooot).unwrap();
                                }
                                match inserter.commit().await {
                                    Ok(_) => {
                                        delivery
                                            .ack(BasicAckOptions::default())
                                            .await
                                            .context(format!("Could not ack in {}", consumer_tag))
                                            .unwrap();
                                    }
                                    Err(e) => {
                                        log::error!("error committing dooots: {:?}", e);
                                        delivery
                                            .nack(BasicNackOptions::default())
                                            .await
                                            .context(format!("Could not nack in {}", consumer_tag))
                                            .unwrap();
                                    }
                                }
                            }
                            Err(e) => {
                                log::error!("error parsing dooot: {:?}", e);
                                delivery
                                    .nack(BasicNackOptions::default())
                                    .await
                                    .context(format!("Could not nack in {}", consumer_tag))
                                    .unwrap();
                            }
                        }
                    }
                    Err(e) => {
                        panic!("{consumer_tag} - Error getting delivery {e}");
                    }
                }
            }
        });

        Ok(inserter_task)
    }
}

// Thread has:
// 1. Inserter
// 2. AMQP consumer
// 3. Channel to receive messages from the main thread

// Main thread has
// 1. Channel to send messages to the thread
// 2. Mapping to Dooot -> Channel
