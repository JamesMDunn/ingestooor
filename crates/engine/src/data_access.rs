use anyhow::Result;
use deadpool_postgres::{Config, Pool, Runtime};
use itertools::Itertools;
use metrics_cloudwatch::metrics;
use step_ingestooor_sdk::schema::SchemaTrait;
use tokio_postgres::{types::ToSql, NoTls};

#[derive(Clone)]
pub struct DataWriter {
    connection_pool: Pool,
}

impl DataWriter {
    pub async fn new(config: Config) -> Result<Self> {
        let connection_pool = config.create_pool(Some(Runtime::Tokio1), NoTls)?;

        Ok(Self { connection_pool })
    }

    pub async fn write_many(&self, schemas: &[impl SchemaTrait + ToSql + Sync]) -> Result<()> {
        //group the schemas by proc name
        let schema_groups = schemas.iter().group_by(|s| s.get_proc_name());

        //grab a client from the pool and start a tx
        let mut client = self.connection_pool.get().await?;
        let transaction = client.transaction().await?;

        //loop through each type
        for schema_group in schema_groups.into_iter() {
            let proc_name = schema_group.0;
            let schemas = schema_group.1.collect::<Vec<_>>();
            let stmt_string = format!("call {}($1)", proc_name);

            log::debug!("writing {} schemas for proc {}", schemas.len(), proc_name);

            //prepare the statement or get from cache
            let statement = transaction.prepare_cached(&stmt_string).await?;
            let result = transaction.execute(&statement, &[&schemas]).await;
            if result.is_err() {
                log::error!(
                    "error writing {} schemas for proc {}: {:?}",
                    schemas.len(),
                    proc_name,
                    result
                );
                metrics::counter!("WriteFailure", schemas.len() as u64, "Proc" => proc_name);
            } else {
                metrics::counter!("WriteSuccess", schemas.len() as u64, "Proc" => proc_name);
            }
            result?;
        }
        transaction.commit().await?;
        Ok(())
    }
}
