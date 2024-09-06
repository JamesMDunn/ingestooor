use std::time::Duration;

use anyhow::Result;
use deadpool_postgres::{Config, GenericClient, Object, Pool, Runtime, Transaction};
use itertools::Itertools;
use metrics_cloudwatch::metrics;
use step_ingestooor_sdk::schema::SchemaTrait;
use tokio::time::sleep;
use tokio_postgres::{types::ToSql, NoTls};

const DEADLOCK_ERR_CODE: &str = "40P01";

#[derive(Clone)]
pub struct DataWriter {
    connection_pool: Pool,
    deadlock_retries: u8,
}

impl DataWriter {
    pub async fn new(config: Config, deadlock_retries: u8) -> Result<Self> {
        let connection_pool = config.create_pool(Some(Runtime::Tokio1), NoTls)?;

        Ok(Self {
            connection_pool,
            deadlock_retries,
        })
    }

    /// Writes an array of a single schema to the database without transactions or retires
    /// The schema insert proc will be picked up by the first item in the vector
    #[allow(dead_code)]
    pub async fn write_single_type_no_tx_no_retry(
        &self,
        schemas: &Vec<impl SchemaTrait + ToSql + Sync>,
    ) -> Result<()> {
        let proc_name = schemas[0].get_proc_name().unwrap();
        let client = self.connection_pool.get().await?;
        let stmt_string = format!("call {}($1)", proc_name);
        let statement = client.prepare_cached(&stmt_string).await?;
        client.execute(&statement, &[schemas]).await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn write_many_no_tx_no_retry(
        &self,
        schemas: &[impl SchemaTrait + ToSql + Sync],
    ) -> Result<()> {
        //group the schemas by proc name and put in vec so they're Sync
        let schema_groups = schemas.iter().group_by(|s| s.get_proc_name());
        let schema_groups: Vec<(Option<&str>, Vec<_>)> = schema_groups
            .into_iter()
            .map(|(k, v)| (k, v.collect::<Vec<_>>()))
            .collect_vec();

        //grab a client from the pool and start a tx
        let client = self.connection_pool.get().await?;

        //loop through each type
        for schema_group in schema_groups.into_iter() {
            let Some(proc_name) = schema_group.0 else {
                continue;
            };
            let schemas = schema_group.1;
            let stmt_string = format!("call {}($1)", proc_name);

            log::debug!("writing {} schemas for proc {}", schemas.len(), proc_name);

            //prepare the statement or get from cache
            let statement = client.prepare_cached(&stmt_string).await?;
            client.execute(&statement, &[&schemas]).await?;
        }
        Ok(())
    }

    pub async fn write_many(&self, schemas: &[impl SchemaTrait + ToSql + Sync]) -> Result<()> {
        //group the schemas by proc name
        let schema_groups = schemas.iter().group_by(|s| s.get_proc_name());
        let schema_groups: Vec<(Option<&str>, Vec<_>)> = schema_groups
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
            for schema_group in schema_groups.iter() {
                let Some(proc_name) = schema_group.0 else {
                    continue;
                };
                let schemas = &schema_group.1;
                let stmt_string = format!("call {}($1)", proc_name);

                log::debug!("writing {} schemas for proc {}", schemas.len(), proc_name);

                //prepare the statement or get from cache
                let statement = transaction.prepare_cached(&stmt_string).await?;
                match transaction.execute(&statement, &[&schemas]).await {
                    Ok(_) => {
                        metrics::counter!("WriteSuccess", schemas.len() as u64, "Proc" => proc_name);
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
                            "error writing {} schemas for proc {}: {:?}",
                            schemas.len(),
                            proc_name,
                            e,
                        );
                        metrics::counter!("WriteFailure", schemas.len() as u64, "Proc" => proc_name);
                        transaction.rollback().await?;
                        return Err(e.into());
                    }
                }
            }
            //all schema groups wrote successfully so don't loop again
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
