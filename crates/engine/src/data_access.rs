use std::time::Duration;

use anyhow::{Context, Result};
use clickhouse::{
    inserter::{Inserter, Quantities},
    Row,
};
use deadpool_postgres::{Config, GenericClient, Object, Pool, Runtime, Transaction};
use futures::StreamExt;
use itertools::Itertools;
use lapin::{
    message::Delivery,
    options::{BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueDeclareOptions},
    types::{AMQPValue, FieldTable},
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
    pub fn make_inserter_task<
        T: Row + ClickhouseDoootTrait + Serialize + DeserializeOwned + Send + 'static,
    >(
        &self,
        amqp_channel: lapin::Channel,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let def = T::default();
        let dooot_name = def.get_dooot_name();
        let table_name = def.get_table_name().context("table name not found")?;
        let queue_name = def.get_queue_name().context("queue name not found")?;
        let consumer_tag = format!("inserter-{}", queue_name);
        let flush_ms = def.get_flush_ms();

        let inserter = self
            .connection
            .inserter::<T>(table_name)?
            .with_period(Some(Duration::from_millis(flush_ms)));

        let mut wrapped_inserter = WrappedInserter {
            inserter,
            amqp_messages: vec![],
            consumer_tag: consumer_tag.clone(),
        };

        let inserter_task = tokio::spawn(
            #[allow(clippy::unwrap_used)]
            async move {
                // Declare the queue
                let full_queue_name = format!("ch.{}", queue_name);
                let full_dlx_name = format!("{}.dead_letter", full_queue_name);
                let mut queue_args = FieldTable::default();
                queue_args.insert(
                    "x-dead-letter-exchange".into(),
                    AMQPValue::ShortString(full_dlx_name.into()),
                );
                amqp_channel
                    .queue_declare(
                        &full_queue_name,
                        QueueDeclareOptions {
                            passive: true,
                            durable: true,
                            ..Default::default()
                        },
                        queue_args,
                    )
                    .await
                    .unwrap();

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
                                    wrapped_inserter.push_message(delivery, pd);
                                    wrapped_inserter.commit_and_flush().await.unwrap();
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
            },
        );

        Ok(inserter_task)
    }
}

struct WrappedInserter<T: Row + Serialize> {
    pub inserter: Inserter<T>,
    pub amqp_messages: Vec<Delivery>,
    pub consumer_tag: String,
}

impl<T: Row + Serialize> WrappedInserter<T> {
    #[allow(clippy::unwrap_used)]
    /// Commit the inserter and flush the messages if the inserter has written any rows
    async fn commit_and_flush(&mut self) -> Result<()> {
        match self.inserter.commit().await {
            Ok(qtys) => {
                if qtys == Quantities::ZERO {
                    // Supposedly nothing to commit/ack, but sanity check if there's messages to ack
                    // If so, nack all messages
                    if !self.amqp_messages.is_empty() {
                        log::error!(
                            "No rows written, but there are {} messages to ack. Nacking all messages",
                            self.amqp_messages.len()
                        );
                        for delivery in self.amqp_messages.drain(..) {
                            delivery
                                .nack(BasicNackOptions::default())
                                .await
                                .context(format!("Could not nack in {}", self.consumer_tag))
                                .unwrap();
                        }
                    }
                    return Ok(());
                }

                for delivery in self.amqp_messages.drain(..) {
                    delivery
                        .ack(BasicAckOptions::default())
                        .await
                        .context(format!("Could not ack in {}", self.consumer_tag))
                        .unwrap();
                }
            }
            Err(e) => {
                log::error!("error committing dooots: {:?}", e);
                for delivery in self.amqp_messages.drain(..) {
                    delivery
                        .nack(BasicNackOptions::default())
                        .await
                        .context(format!("Could not nack in {}", self.consumer_tag))
                        .unwrap();
                }
            }
        }

        Ok(())
    }

    pub fn push_message(&mut self, message: Delivery, dooots: Vec<T>) {
        for dooot in dooots.into_iter() {
            self.inserter.write(&dooot).unwrap();
        }
        self.amqp_messages.push(message);
    }
}
