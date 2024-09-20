use std::future::{self, IntoFuture};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::parser_manager::ParserManager;
use anyhow::{anyhow, Result};
use futures_util::{Future, FutureExt, StreamExt};
use itertools::Itertools;
use lapin::message::Delivery;
use lapin::{
    acker::Acker,
    options::{BasicAckOptions, BasicConsumeOptions, BasicNackOptions, BasicQosOptions},
    types::FieldTable,
    Consumer,
};
use log::{debug, info};
use metrics_cloudwatch::metrics;
use solana_transaction_status::{
    EncodedConfirmedTransactionWithStatusMeta, EncodedTransactionWithStatusMeta,
};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::SchemaTrait;
use step_ingestooor_sdk::structs::cache_manager::CacheInstance;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
use step_ingestooor_sdk::{
    decoded_transaction::{standardized_decoded_transaction, DecodedTransaction},
    schema::Schema,
    utils::step_utils::StepUtils,
};
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::mpsc::Receiver;

use indexer_rabbitmq::geyser::{Message, TransactionNotify};
use step_ingestooor_parsers::TransactionParserTrait;

use crate::data_access::DataWriter;
use crate::rabbit_factory::UserRabbitQueueInfo;

const SCHEMAS_EXTRA_SECS_AFTER_STOP: u64 = 5;

pub struct Ingestooor {
    rabbit: lapin::Connection,
    rpc_client: RpcInstance,
    cache_manager: CacheInstance,
    queue_info: UserRabbitQueueInfo,
    data_writer: Option<DataWriter>,
    debug_user: Option<String>,
    prefetch: u16,
    step_utils: Rc<StepUtils>,
    term_signal_incoming: Arc<AtomicBool>,
    term_signal_schema: Arc<AtomicBool>,
}

impl Ingestooor {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rabbit: lapin::Connection,
        rpc_client: RpcInstance,
        cache_manager: CacheInstance,
        queue_info: UserRabbitQueueInfo,
        data_writer: Option<DataWriter>,
        debug_user: Option<String>,
        prefetch: u16,
        step_utils: Rc<StepUtils>,
        term_signal_incoming: Arc<AtomicBool>,
        term_signal_schema: Arc<AtomicBool>,
    ) -> Result<Ingestooor> {
        let ingestooor = Ingestooor {
            rabbit,
            rpc_client,
            cache_manager,
            queue_info,
            data_writer,
            debug_user,
            prefetch,
            step_utils,
            term_signal_incoming,
            term_signal_schema,
        };

        Ok(ingestooor)
    }

    pub async fn run(&self, consume_parse: bool, write_db: bool) -> Result<()> {
        debug!("running ingestooor with prefetch {}", self.prefetch);

        //these are futures that are actively waited on
        let mut futures: Vec<Pin<Box<dyn Future<Output = Result<()>>>>> = vec![];

        //used to shutdown rabbit, which ends consumer stream processing
        let (rabbit_close_tx, rabbit_close_rx) = tokio::sync::oneshot::channel::<()>();
        let rabbit_closer = async move {
            log::warn!("signal to close rabbit received");
            rabbit_close_rx.await.ok();
            let _ = self.rabbit.close(200, "Goodbye!").await;
            log::warn!("rabbit closed");
            Ok(())
        };
        futures.push(Box::pin(rabbit_closer));

        //this is our shutdown logic
        //we want aa clean shutdown to gracefully stop consuing from the incoming queue,
        //and to allow the schema writer to finish writing any schemas it has in memory
        //then allow the db writer to finish writing any schemas in the rabbit queue.
        //we give it a fixed amount of time for that to happen, then we stop the db writer
        //and close the rabbit connection
        let term_signal_incoming_setter = self.term_signal_incoming.clone();
        let term_signal_schema_setter = self.term_signal_schema.clone();
        let signal_task = tokio::spawn(async move {
            // Listen for SIGTERM and SIGINT
            let mut term_signal = signal(SignalKind::terminate()).unwrap();
            let mut int_signal = signal(SignalKind::interrupt()).unwrap();

            //wait for either trigger
            tokio::select! {
                _ = term_signal.recv() => {
                    log::info!("received SIGTERM");
                }
                _ = int_signal.recv() => {
                    log::info!("received SIGINT");
                }
            }

            log::info!("stopping incoming parsing...");
            term_signal_incoming_setter.store(true, std::sync::atomic::Ordering::Relaxed);
            log::info!(
                "waiting {SCHEMAS_EXTRA_SECS_AFTER_STOP} seconds to allow schemas to write..."
            );
            tokio::time::sleep(std::time::Duration::from_secs(
                SCHEMAS_EXTRA_SECS_AFTER_STOP,
            ))
            .await;
            log::info!("stopping schema writing...");
            //for whatever reason, this wont stop our schema consumer task
            //leaving here to display intent
            term_signal_schema_setter.store(true, std::sync::atomic::Ordering::Relaxed);
            //the schema writer task will wait for the rabbit to close before stopping
            //so its a bit wonky here but the point is that we need something to interrupt the
            //schema consumer task which is hanging on for_each_concurrent
            rabbit_close_tx.send(()).unwrap();
        });

        if consume_parse {
            let (consumer_task, schema_receiver) = self.create_message_consumer().await?;
            info!("created consumer task");
            let schema_writer_task = self.create_schema_writer(schema_receiver);
            info!("created schema writer task");
            futures.push(Box::pin(consumer_task));
            futures.push(Box::pin(schema_writer_task));
        }
        if write_db {
            if self.data_writer.is_some() {
                let db_writer_task = self.create_schema_consumer();
                info!("created db writer task");
                futures.push(Box::pin(db_writer_task));
            } else {
                info!("no db writer task created as no PG_HOST is defined");
            }
        }
        let r = futures::future::try_join_all(futures).await;
        //this is an err if any of the futures fail, otherwise if Ok it means all futures completed successfully
        //we treat both scenarios the same, as we want to stop the ingestooor
        r?;
        signal_task.await?;
        log::error!("ingestooor has ended, pausing for 3s for cleanest exit");
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        Ok(())
    }

    async fn create_consumer(&self, name: String, queue_name: String) -> Result<Consumer> {
        let recv_channel = self.rabbit.create_channel().await?;
        recv_channel
            .basic_qos(self.prefetch, BasicQosOptions::default())
            .await?;
        let consumer_tag = format!(
            "ingestooor-{}{}",
            name,
            self.debug_user
                .clone()
                .map(|s| format!("-{}", s))
                .unwrap_or("".into())
        );
        let consumer = recv_channel
            .basic_consume(
                &queue_name,
                &consumer_tag,
                BasicConsumeOptions::default(),
                FieldTable::default(),
            )
            .await?;
        Ok(consumer)
    }

    /// Create a consumer task that reads from the transaction queue and sends schema vectors to a local channel
    async fn create_message_consumer(
        &self,
    ) -> Result<(
        impl Future<Output = Result<()>> + '_,
        Receiver<(Acker, Vec<Schema>)>,
    )> {
        let consumer = self
            .create_consumer(
                "message".to_string(),
                self.queue_info.incoming_queue_name.clone(),
            )
            .await?;
        // schema sender
        // todo: make this channel size configurable
        let (schema_sender, schema_receiver) = tokio::sync::mpsc::channel(1_000);

        //spawn a thread to read from rabbit and write to the channel
        //create a shared parser manager
        let parser_manager: Rc<ParserManager> = Rc::new(ParserManager::default());
        let read_task = consumer
            //pop a clone of the sender and the parser manager onto the stream
            .map(move |a| {
                (
                    a,
                    schema_sender.clone(),
                    parser_manager.clone(), //create another reference to the parser manager
                    self.cache_manager.clone(),
                    self.rpc_client.clone(),
                    self.step_utils.clone(),
                    self.term_signal_incoming.clone(),
                )
            })
            .take_while(|(.., term_signal)| {
                let is_term = term_signal.load(std::sync::atomic::Ordering::Relaxed);
                if is_term {
                    log::info!("received term signal, stopping message consumer");
                }
                future::ready(!is_term)
            })
            //for each message, spawn a new task to process it
            .for_each_concurrent(
                None,
                |(
                    delivery,
                    schema_sender,
                    parser_manager,
                    redis_conn,
                    rpc_client,
                    step_utils,
                    ..,
                )| async move {
                    //a message was received

                    // multithreading this doesn't really do much
                    // would likely have to use threadlocal rabbit channels for receiving
                    // to get real multithreaded performance

                    // if uncommenting below to multithread, you have to change
                    // ParserManager and Cache reference above to be in an Arc instead of an Rc.

                    // tokio::spawn(async move {
                    Self::process_delivery(
                        delivery,
                        schema_sender,
                        parser_manager,
                        redis_conn,
                        rpc_client,
                        step_utils,
                    )
                    .await;
                    // }).await
                    //     .map_err(anyhow::Error::from)
                    //     .expect("failed to join process_delivery task");
                },
            )
            .map(|_| {
                log::warn!("incoming receiving stopped");
                Ok(())
            });

        Ok((read_task, schema_receiver))
    }

    async fn process_delivery(
        delivery: lapin::Result<Delivery>,
        schema_sender: tokio::sync::mpsc::Sender<(Acker, Vec<Schema>)>,
        parser_manager: Rc<ParserManager>,
        cache: CacheInstance,
        rpc_client: RpcInstance,
        step_utils: Rc<StepUtils>,
    ) {
        match delivery {
            Ok(delivery) => {
                let message = serde_json::from_slice(delivery.data.as_slice());
                match message {
                    Ok(message) => {
                        let schema = Self::parser_entrypoint(
                            &parser_manager,
                            message,
                            cache,
                            rpc_client,
                            &step_utils,
                        )
                        .await;
                        match schema {
                            Ok(schema) => {
                                if !schema.is_empty() {
                                    //send the schema to the schema sender task
                                    schema_sender
                                        .send((delivery.acker, schema))
                                        .await
                                        .expect("failed to send schema to schema sender");
                                } else {
                                    //ack the no schema message
                                    delivery
                                        .ack(BasicAckOptions::default())
                                        .await
                                        .expect("failed to ack message");
                                }
                            }
                            Err(e) => {
                                log::error!("failed to parse message; nacking: {e:#?}");
                                delivery
                                    .nack(BasicNackOptions::default())
                                    .await
                                    .expect("failed to nack message");
                            }
                        }
                    }
                    Err(e) => {
                        log::error!("failed to deserialize message: {e:#?}");
                        delivery
                            .nack(BasicNackOptions::default())
                            .await
                            .expect("failed to nack message");
                    }
                }
            }
            Err(e) => {
                log::error!("failed to receive message: {e:#?}");
                panic!("failed to receive message: {e:#?}")
            }
        }
    }

    /// Create a writer task that sends schema vectors to the schema exchange
    async fn create_schema_writer(
        &self,
        mut schema_receiver: Receiver<(Acker, Vec<Schema>)>,
    ) -> Result<()> {
        let send_channel = self.rabbit.create_channel().await?;
        //enable transactions
        let schema_exchange_name = self.queue_info.schema_queue_name.clone();

        let mut recv_buffer = Vec::with_capacity(1000);

        // Will be emptied on every loop, so use up to capacity
        let recv_without_realloc = recv_buffer.capacity();
        loop {
            schema_receiver
                .recv_many(&mut recv_buffer, recv_without_realloc)
                .await;

            log::debug!("received {} schema vectors", recv_buffer.len());

            //per docs, if 0 is recieved, this means the sender has been dropped
            if recv_buffer.is_empty() {
                log::warn!("no schema vectors received, channel is closed");
                break;
            }

            'outer: for (delivery, schema) in recv_buffer.drain(..) {
                //group by name
                let schema = schema.into_iter().group_by(|a| a.get_schema_name());

                for (schema_name, schema) in schema.into_iter() {
                    let schema = schema.collect::<Vec<_>>();
                    log::debug!(
                        "sending schema {schema_name} message with {} schemas to {schema_exchange_name}",
                        schema.len(),
                    );
                    //we do a newline seperated json for clickhouse's JsonEachRow format
                    let bytes = schema
                        .iter()
                        .map(|a| serde_json::to_string(a).unwrap())
                        .join("\n")
                        .into_bytes();
                    let send_result = send_channel
                        .basic_publish(
                            &schema_exchange_name,
                            schema_name,
                            lapin::options::BasicPublishOptions::default(),
                            bytes.as_slice(),
                            lapin::BasicProperties::default(),
                        )
                        .await;
                    if let Err(e) = send_result {
                        log::error!("failed to send schema message, nacking: {e:#?}");
                        delivery
                            .nack(lapin::options::BasicNackOptions::default())
                            .await
                            .unwrap();
                        break 'outer;
                    }
                }
                log::trace!("acked message after sending schema message");
                delivery
                    .ack(lapin::options::BasicAckOptions::default())
                    .await
                    .unwrap();
            }
        }
        log::info!("schema rabbit writer has ended");
        Ok(())
    }

    async fn create_schema_consumer(&self) -> Result<()> {
        let consumer = self
            .create_consumer(
                "schema".to_string(),
                self.queue_info.schema_queue_name.clone(),
            )
            .await?;
        let data_writer = self.data_writer.as_ref().unwrap();

        //note this is somehow blocked on an active rabbit connection, thus the closing of the
        //connection in the rabbit_closer in the main method is what breaks out of here
        //I'm not clear on why the take_while works against the incoming queue but not the schema queue
        let read_task = consumer
            .take_while(|_| {
                let is_term = self.term_signal_schema.load(std::sync::atomic::Ordering::Relaxed);
                if is_term {
                    log::info!("received term signal, stopping schema consumer");
                }
                future::ready(!is_term)
            })
            // .chunks(500) //todo make this configurable
            .for_each_concurrent(None, move |delivery| async move {
                log::debug!("received schema message");
                // let delivery: Result<Vec<Delivery>, lapin::Error> = delivery.into_iter().collect();
                let delivery = delivery.expect("failed to receive schema message");
                let schema_strings = delivery.data.split(|a| *a == b'\n');
                let message = schema_strings
                    .map(serde_json::from_slice)
                    .collect::<Result<Vec<Schema>, _>>();
                match message {
                    Ok(schemas) => {
                        log::debug!("received schemas of length: {:#?}", schemas.len());
                        let result = data_writer.write_many(&schemas).await;
                        match result {
                            Ok(_) => {
                                log::trace!("acked message after writing schemas");
                                delivery
                                    .ack(BasicAckOptions::default())
                                    .await
                                    .expect("failed to ack message");
                            }
                            Err(e) => {
                                log::error!("failed to write schemas; nacking messages: {e}");
                                delivery
                                    .nack(BasicNackOptions::default())
                                    .await
                                    .expect("failed to nack message");
                            }
                        }
                    }
                    Err(e) => {
                        let msg_string = String::from_utf8(delivery.data.clone()).unwrap_or_else(|_|"cant parse".to_string());
                        log::error!("failed to deserialize schema message: {e:#?}. Msg value is {msg_string}");
                        delivery
                            .nack(BasicNackOptions::default())
                            .await
                            .expect("failed to nack message");
                    }
                }
            })
            .into_future();
        read_task.await;
        log::info!("schema consumer has ended");
        Ok(())
    }

    async fn parser_entrypoint(
        parser_manager: &ParserManager,
        message: Message,
        redis_conn: CacheInstance,
        rpc_client: RpcInstance,
        step_utils: &StepUtils,
    ) -> Result<Vec<Schema>> {
        // Initialize return value
        let mut schema: Vec<Schema> = vec![];

        match message {
            Message::TransactionNotify(tx) => {
                let TransactionNotify {
                    transaction:
                        EncodedConfirmedTransactionWithStatusMeta {
                            slot,
                            block_time,
                            transaction:
                                EncodedTransactionWithStatusMeta {
                                    transaction,
                                    meta,
                                    version: _,
                                },
                            index_in_block,
                            slot_second_idx,
                        },
                } = *tx;

                let block_time = block_time.ok_or(anyhow!("tx has no block time"))?;
                let converted_bt_micros =
                    convert_blocktime_to_micros(block_time, slot_second_idx, Some(index_in_block))?;
                // Decode transaction.
                // This was done in this way so that any base58/base64 decoding
                // that needs to get done on binary only gets done once per transaction.
                //
                // This essentially standardizes all the different transaction types
                let decoded_transaction: DecodedTransaction = match standardized_decoded_transaction(
                    converted_bt_micros,
                    transaction,
                    meta.unwrap(),
                    slot,
                ) {
                    Ok(value) => value,

                    // May not be able to standardize or decode transaction.
                    // Not parsable, so return empty schema.
                    Err(_empty_schema) => {
                        return Err(anyhow::anyhow!("failed to decode transaction"))
                    }
                };

                log::trace!(
                    "decoded transaction: {}",
                    decoded_transaction.get_signature()
                );
                for parser in parser_manager.get_parsers_for_transaction(&decoded_transaction) {
                    let redis_conn_copy = redis_conn.clone();
                    let rpc_copy = rpc_client.clone();
                    let parser_name = parser.get_name();

                    let parser_result = parser
                        .invoke(
                            &decoded_transaction,
                            &mut schema,
                            redis_conn_copy,
                            rpc_copy,
                            step_utils,
                        )
                        .await;
                    match parser_result {
                        Ok(_) => {
                            //metrics for each schema generated
                            for s in schema.iter() {
                                metrics::increment_counter!("Generated", "Schema" => s.get_schema_name());
                                metrics::increment_counter!("InvokeSuccess", "Parser" => parser_name);
                            }
                        }
                        Err(e) => {
                            metrics::increment_counter!("InvokeFailure", "Parser" => parser_name);
                            log::error!(
                                "parser {} failed on tx: {} with error: {:#?}",
                                parser_name,
                                decoded_transaction.get_signature(),
                                e
                            );
                            return Err(e);
                        }
                    }
                }
            }

            Message::SlotStatisticsNotify(ss) => {
                log::trace!("received SlotStatisticsNotify");
                parser_manager
                    .get_slot_stats_parser()
                    .invoke(ss, &mut schema)?
            }

            // Other message types
            Message::BlockMetadataNotify(_)
            | Message::SlotStatusNotify(_)
            | Message::InstructionNotify(_)
            | Message::AccountUpdate(_) => {
                log::error!("ignoring other");
            }
        }

        Ok(schema)
    }
}
