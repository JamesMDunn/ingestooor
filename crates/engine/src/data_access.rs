use std::{
    sync::{atomic::AtomicBool, Arc},
    time::Duration,
};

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
    options::{
        BasicAckOptions, BasicConsumeOptions, BasicNackOptions, QueueBindOptions,
        QueueDeclareOptions,
    },
    types::{AMQPValue, FieldTable},
};
use metrics_cloudwatch::metrics;
use serde::{de::DeserializeOwned, Serialize};
use step_ingestooor_sdk::dooot::{ClickhouseDoootTrait, DoootTrait};
use tokio::time::{sleep, timeout};
use tokio_postgres::{types::ToSql, NoTls};

use crate::rabbit_factory::UserRabbitQueueInfo;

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
pub struct CHDataWriter<'a> {
    connection: clickhouse::Client,
    ch_period_bias_pct: f64,
    amqp_channel: lapin::Channel,
    amqp_settings: &'a UserRabbitQueueInfo,
    ch_max_flush_ms: u64,
    term_signal_ch: Arc<AtomicBool>,
}

impl<'a> CHDataWriter<'a> {
    pub fn new(
        connection: clickhouse::Client,
        ch_period_bias_pct: f64,
        amqp_channel: lapin::Channel,
        amqp_settings: &'a UserRabbitQueueInfo,
        ch_max_flush_ms: u64,
        term_signal_ch: Arc<AtomicBool>,
    ) -> Self {
        Self {
            connection,
            ch_period_bias_pct,
            amqp_channel,
            amqp_settings,
            ch_max_flush_ms,
            term_signal_ch,
        }
    }

    pub fn make_inserter_task<
        T: Row + ClickhouseDoootTrait + Serialize + DeserializeOwned + Send + 'static,
    >(
        &self,
    ) -> Result<tokio::task::JoinHandle<()>> {
        let def = T::default();
        let dooot_name = def.get_dooot_name();
        let table_name = def.get_table_name().context("table name not found")?;
        let queue_name = def.get_queue_name().context("queue name not found")?;
        let consumer_tag = format!("inserter-{}", queue_name);
        let mut flush_ms = def.get_flush_ms();
        let max_flush_ms = self.ch_max_flush_ms;
        if flush_ms > max_flush_ms {
            log::warn!(
                "flush_ms {} is greater than max_flush_ms {} for dooot {}. Setting flush_ms to max_flush_ms",
                flush_ms,
                max_flush_ms,
                dooot_name
            );
            flush_ms = max_flush_ms;
        }

        let inserter = self
            .connection
            .inserter::<T>(table_name)?
            .with_period(Some(Duration::from_millis(flush_ms)))
            .with_period_bias(self.ch_period_bias_pct);

        let mut wrapped_inserter = WrappedInserter {
            inserter,
            amqp_messages: Vec::with_capacity(5000),
            consumer_tag: consumer_tag.clone(),
        };

        let UserRabbitQueueInfo {
            debug_user,
            ch_dlx_name,
            ch_exchange_name,
            auto_delete,
            ..
        } = self.amqp_settings;

        let ch_exchange_name = ch_exchange_name.clone();

        let full_queue_name = if let Some(debug_user) = debug_user {
            format!("ch.{queue_name}.debug.{debug_user}")
        } else {
            format!("ch.{queue_name}")
        };

        let dlq_name = format!("{full_queue_name}.dead-letter");

        let is_debug = debug_user.is_some();
        let auto_delete = *auto_delete;
        let dlx_name = ch_dlx_name.clone();

        let amqp_channel = self.amqp_channel.clone();
        let term_signal_ch = self.term_signal_ch.clone();

        let inserter_task = tokio::spawn(
            #[allow(clippy::unwrap_used)]
            async move {
                let mut queue_args = FieldTable::default();
                queue_args.insert(
                    "x-dead-letter-exchange".into(),
                    AMQPValue::LongString(dlx_name.clone().into()),
                );
                // Declare the queue
                log::info!("Declaring queue: {full_queue_name}");
                amqp_channel
                    .queue_declare(
                        &full_queue_name,
                        QueueDeclareOptions {
                            durable: !is_debug,
                            auto_delete,
                            exclusive: auto_delete,
                            ..Default::default()
                        },
                        queue_args,
                    )
                    .await
                    .context(format!("Failed to declare queue {full_queue_name}"))
                    .unwrap();

                // Declare the DLQ
                log::info!("Declaring DLQ: {dlq_name}");
                amqp_channel
                    .queue_declare(
                        &dlq_name,
                        QueueDeclareOptions {
                            durable: !is_debug,
                            auto_delete,
                            exclusive: auto_delete,
                            ..Default::default()
                        },
                        FieldTable::default(),
                    )
                    .await
                    .context(format!("Failed to declare DLQ {dlq_name}"))
                    .unwrap();

                // Bind the DLQ to the DLX
                log::info!("Binding DLQ to DLX: {dlq_name} -> {dlx_name}");
                amqp_channel
                    .queue_bind(
                        &dlq_name,
                        &dlx_name,
                        dooot_name,
                        QueueBindOptions::default(),
                        FieldTable::default(),
                    )
                    .await
                    .context(format!("Failed to bind DLQ {dlq_name} to DLX {dlx_name}"))
                    .unwrap();

                // Bind queue to CH_EXCHANGE
                log::info!("Binding queue to CH_EXCHANGE: {full_queue_name} -> {ch_exchange_name}");
                amqp_channel
                    .queue_bind(
                        &full_queue_name,
                        &ch_exchange_name,
                        dooot_name,
                        QueueBindOptions::default(),
                        FieldTable::default(),
                    )
                    .await
                    .context(format!(
                        "Failed to bind queue {full_queue_name} to CH_EXCHANGE {ch_exchange_name}"
                    ))
                    .unwrap();

                // Create consumer
                log::info!("Creating consumer: {consumer_tag}");
                let mut consumer = amqp_channel
                    .basic_consume(
                        &full_queue_name,
                        &consumer_tag,
                        BasicConsumeOptions::default(),
                        FieldTable::default(),
                    )
                    .await
                    .context(format!("Failed to create consumer {consumer_tag}"))
                    .unwrap();

                log::info!("Starting {dooot_name} consumer");

                loop {
                    // Check if the termination signal is set
                    if term_signal_ch.load(std::sync::atomic::Ordering::Relaxed) {
                        log::info!("Termination signal received, stopping {dooot_name} consumer");
                        break;
                    }

                    let time_left = wrapped_inserter
                        .inserter
                        .time_left()
                        .unwrap_or_else(|| Duration::from_millis(flush_ms));

                    // consumer.next() is cancel-safe to use with tokio::time::timeout
                    let delivery = match timeout(time_left, consumer.next()).await {
                        Ok(d) => d,
                        Err(_) => {
                            // Went past the time limit, flush the inserter, to not cause a timeout error
                            wrapped_inserter.commit_and_flush().await;

                            continue;
                        }
                    };

                    let Some(delivery) = delivery else {
                        // StreamExt Iterator finished
                        break;
                    };

                    match delivery {
                        Ok(delivery) => {
                            let parsed_dooots: Result<Vec<T>, _> = delivery
                                .data
                                .split(|b| *b == b'\n')
                                .map(serde_json::from_slice)
                                .collect();

                            match parsed_dooots {
                                Ok(pd) => {
                                    wrapped_inserter
                                        .push_message(delivery, pd)
                                        .context(format!(
                                            "Failed to push message into WrappedInserter for {}",
                                            consumer_tag
                                        ))
                                        .unwrap();
                                    wrapped_inserter.commit_and_flush().await;
                                }
                                Err(e) => {
                                    log::error!("error parsing dooots: {:?}", e);
                                    delivery
                                        .nack(BasicNackOptions::default())
                                        .await
                                        .context(format!(
                                            "Could not nack message in {}",
                                            consumer_tag
                                        ))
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
    async fn commit_and_flush(&mut self) {
        match self.inserter.commit().await {
            Ok(qtys) => {
                if qtys == Quantities::ZERO {
                    // No rows written, nothing to commit/ack
                    return;
                }

                log::debug!("Acking {} messages", self.amqp_messages.len());
                for delivery in self.amqp_messages.drain(..) {
                    delivery
                        .ack(BasicAckOptions::default())
                        .await
                        .unwrap_or_else(|_| panic!("Could not ack in {}", self.consumer_tag));
                }
            }
            Err(e) => {
                log::error!(
                    "error committing dooots for {}: {:?}. Nacking {} messages",
                    self.consumer_tag,
                    e,
                    self.amqp_messages.len()
                );
                for delivery in self.amqp_messages.drain(..) {
                    delivery
                        .nack(BasicNackOptions::default())
                        .await
                        .unwrap_or_else(|_| panic!("Could not nack in {}", self.consumer_tag));
                }
            }
        }
    }

    pub fn push_message(&mut self, message: Delivery, dooots: Vec<T>) -> Result<()> {
        for dooot in dooots.into_iter() {
            self.inserter.write(&dooot)?;
        }
        self.amqp_messages.push(message);

        Ok(())
    }
}
