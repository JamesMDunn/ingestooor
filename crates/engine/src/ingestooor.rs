use std::future::{self, IntoFuture};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use super::parser_manager::ParserManager;
use anyhow::{Context, Result};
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
use step_ingestooor_sdk::dooot::{
    AccountInfoDooot, ClaimableBalanceUserDooot, ClmmGlobalDooot, ClmmTickGlobalDooot,
    ClmmUserDooot, ClobFillGlobalDooot, ClobGlobalDooot, ClobUserDooot, DlmmGlobalDooot,
    DlmmUserDooot, DoootTrait, FarmGlobalDooot, FarmInfoDooot, FarmUserDooot, LPInfoDooot,
    LendingGlobalDooot, LendingUserDooot, LiquidityChangeEventDooot, ManagedAccountUserDooot,
    MintInfoDooot, MintSupplyGlobalDooot, MintUnderlyingsGlobalDooot, NativeStakeEventDooot,
    OraclePriceEventDooot, PsDefiTunaFusionPoolDooot, PsDefiTunaLendingPositionDooot,
    PsDefiTunaMarketDooot, PsDefiTunaTunaPositionDooot, PsDefiTunaVaultDooot,
    PsNxLendFragmetricPoolDooot, PsNxLendFragmetricUserDooot, PsNxLendLendingAccountDooot,
    PsNxLendLendingPoolDooot, PsNxLendPositionDooot, PsNxLendSolayerPoolDooot,
    PsNxLendVSolPoolDooot, PsNxLendVSolPositionDooot, PsNxLeverageJupiterAccountDooot,
    PsNxLeverageMarginAccountDooot, PsNxLeverageMarginPoolDooot, RepeatingOrderUserDooot,
    RewardOptionUserDooot, SlotStatsGlobalDooot, SolBalanceUserDooot, SolTransferEventDooot,
    SubscriptionPurchaseEventDooot, SubscriptionUserDooot, SwapEventDooot, TokenBalanceUserDooot,
    TokenMissingOwnerGlobalDooot, TokenPriceGlobalDooot, TokenTransferEventDooot, VaultInfoDooot,
    YieldBearingGlobalDooot,
};
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
use step_ingestooor_sdk::{
    decoded_transaction::{standardized_decoded_transaction, DecodedTransaction},
    dooot::Dooot,
    utils::step_utils::StepUtils,
};
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::mpsc::Receiver;

use crate::data_access::{CHDataWriter, PGDataWriter};
use crate::hybrid_cache_manager::CacheInstance;
use crate::rabbit_factory::UserRabbitQueueInfo;
use indexer_rabbitmq::geyser::{Message, TransactionNotify};
use step_ingestooor_parsers::TransactionParserTrait;

const SCHEMAS_EXTRA_SECS_AFTER_STOP: u64 = 5;

pub struct Ingestooor {
    rabbit: lapin::Connection,
    cache_manager: CacheInstance,
    queue_info: UserRabbitQueueInfo,
    data_writer: Option<PGDataWriter>,
    ch_client: Option<clickhouse::Client>,
    ch_period_bias_pct: f64,
    ch_max_flush_ms: u64,
    debug_user: Option<String>,
    prefetch: u16,
    step_utils: Rc<StepUtils>,
    term_signal_incoming: Arc<AtomicBool>,
    term_signal_dooot: Arc<AtomicBool>,
    term_signal_ch: Arc<AtomicBool>,
}

impl Ingestooor {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rabbit: lapin::Connection,
        cache_manager: CacheInstance,
        queue_info: UserRabbitQueueInfo,
        data_writer: Option<PGDataWriter>,
        ch_client: Option<clickhouse::Client>,
        ch_period_bias_pct: f64,
        ch_max_flush_ms: u64,
        debug_user: Option<String>,
        prefetch: u16,
        step_utils: Rc<StepUtils>,
        term_signal_incoming: Arc<AtomicBool>,
        term_signal_dooot: Arc<AtomicBool>,
        term_signal_ch: Arc<AtomicBool>,
    ) -> Result<Ingestooor> {
        let ingestooor = Ingestooor {
            rabbit,
            cache_manager,
            queue_info,
            data_writer,
            ch_client,
            ch_period_bias_pct,
            ch_max_flush_ms,
            debug_user,
            prefetch,
            step_utils,
            term_signal_incoming,
            term_signal_dooot,
            term_signal_ch,
        };

        Ok(ingestooor)
    }

    pub async fn run(&self, consume_parse: bool, write_pg: bool, write_ch: bool) -> Result<()> {
        debug!("running ingestooor with prefetch {}", self.prefetch);

        //these are futures that are actively waited on
        let mut futures: Vec<Pin<Box<dyn Future<Output = Result<()>>>>> = vec![];

        //used to shutdown rabbit, which ends consumer stream processing
        let (rabbit_close_tx, rabbit_close_rx) = tokio::sync::oneshot::channel::<()>();
        let rabbit_closer = async move {
            rabbit_close_rx.await.ok();
            log::warn!("signal to close rabbit received");
            let _ = self.rabbit.close(200, "Goodbye!").await;
            log::warn!("rabbit closed");
            Ok(())
        };
        futures.push(Box::pin(rabbit_closer));

        //this is our shutdown logic
        //we want aa clean shutdown to gracefully stop consuing from the incoming queue,
        //and to allow the dooot writer to finish writing any dooots it has in memory
        //then allow the db writer to finish writing any dooots in the rabbit queue.
        //we give it a fixed amount of time for that to happen, then we stop the db writer
        //and close the rabbit connection
        let term_signal_incoming_setter = self.term_signal_incoming.clone();
        let term_signal_dooot_setter = self.term_signal_dooot.clone();
        let term_signal_ch_setter = self.term_signal_ch.clone();
        let signal_task = tokio::spawn(
            #[allow(clippy::unwrap_used)]
            async move {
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
                    "waiting {SCHEMAS_EXTRA_SECS_AFTER_STOP} seconds to allow dooots to write..."
                );
                tokio::time::sleep(std::time::Duration::from_secs(
                    SCHEMAS_EXTRA_SECS_AFTER_STOP,
                ))
                .await;
                log::info!("stopping dooot writing...");
                //for whatever reason, this wont stop our dooot consumer task
                //leaving here to display intent
                term_signal_dooot_setter.store(true, std::sync::atomic::Ordering::Relaxed);
                term_signal_ch_setter.store(true, std::sync::atomic::Ordering::Relaxed);
                //the dooot writer task will wait for the rabbit to close before stopping
                //so its a bit wonky here but the point is that we need something to interrupt the
                //dooot consumer task which is hanging on for_each_concurrent
                rabbit_close_tx.send(()).unwrap();
            },
        );

        if consume_parse {
            let (consumer_task, dooot_receiver) = self.create_message_consumer().await?;
            info!("created consumer task");
            let dooot_writer_task = self.create_dooot_writer(dooot_receiver);
            info!("created dooot writer task");
            futures.push(Box::pin(consumer_task));
            futures.push(Box::pin(dooot_writer_task));
        }
        if write_pg {
            if self.data_writer.is_some() {
                let db_writer_task = self.create_dooot_consumer();
                info!("created db writer task");
                futures.push(Box::pin(db_writer_task));
            } else {
                info!("no db writer task created as no PG_HOST is defined");
            }
        }

        if write_ch {
            let ch_writer_task = self.create_clickhouse_doooot_consumer();
            info!("created clickhouse writer task");
            futures.push(Box::pin(ch_writer_task));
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

    /// Create a consumer task that reads from the transaction queue and sends dooot vectors to a local channel
    async fn create_message_consumer(
        &self,
    ) -> Result<(
        impl Future<Output = Result<()>> + '_,
        Receiver<(Acker, Vec<Dooot>)>,
    )> {
        let consumer = self
            .create_consumer(
                "message".to_string(),
                self.queue_info.incoming_queue_name.clone(),
            )
            .await?;
        // dooot sender
        // todo: make this channel size configurable
        let (dooot_sender, dooot_receiver) = tokio::sync::mpsc::channel(1_000);

        //spawn a thread to read from rabbit and write to the channel
        //create a shared parser manager
        let parser_manager: Rc<ParserManager> = Rc::new(ParserManager::default());
        let read_task = consumer
            //pop a clone of the sender and the parser manager onto the stream
            .map(move |a| {
                (
                    a,
                    dooot_sender.clone(),
                    parser_manager.clone(), //create another reference to the parser manager
                    self.cache_manager.clone(),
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
                    dooot_sender,
                    parser_manager,
                    cache_manager,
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
                        dooot_sender,
                        parser_manager,
                        cache_manager,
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

        Ok((read_task, dooot_receiver))
    }

    async fn process_delivery(
        delivery: lapin::Result<Delivery>,
        dooot_sender: tokio::sync::mpsc::Sender<(Acker, Vec<Dooot>)>,
        parser_manager: Rc<ParserManager>,
        cache_manager: CacheInstance,
        step_utils: Rc<StepUtils>,
    ) {
        match delivery {
            Ok(delivery) => {
                let message = serde_json::from_slice(delivery.data.as_slice());
                match message {
                    Ok(message) => {
                        let dooot = Self::parser_entrypoint(
                            &parser_manager,
                            message,
                            cache_manager,
                            &step_utils,
                        )
                        .await;
                        match dooot {
                            Ok(dooot) => {
                                if !dooot.is_empty() {
                                    //send the dooot to the dooot sender task
                                    dooot_sender
                                        .send((delivery.acker, dooot))
                                        .await
                                        .expect("failed to send dooot to dooot sender");
                                } else {
                                    //ack the no dooot message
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

    /// Create a writer task that sends dooot vectors to the dooot exchange
    async fn create_dooot_writer(
        &self,
        mut dooot_receiver: Receiver<(Acker, Vec<Dooot>)>,
    ) -> Result<()> {
        log::debug!("creating dooot writer");
        if self.prefetch > 16000 {
            log::warn!(
                "Opening dooot channel... This might fail/hang if prefetch is too high, which it seems to be (current: {})",
                self.prefetch
            );
        }
        let send_channel = self.rabbit.create_channel().await?;
        log::debug!("Dooot channel opened");
        //enable transactions
        let dooot_exchange_name = self.queue_info.dooot_queue_name.clone();

        let mut recv_buffer = Vec::with_capacity(1000);

        // Will be emptied on every loop, so use up to capacity
        let recv_without_realloc = recv_buffer.capacity();
        log::debug!("Starting dooot writer loop");
        loop {
            log::debug!("waiting for dooot vectors");
            dooot_receiver
                .recv_many(&mut recv_buffer, recv_without_realloc)
                .await;

            log::debug!("received {} dooot vectors", recv_buffer.len());

            //per docs, if 0 is recieved, this means the sender has been dropped
            if recv_buffer.is_empty() {
                log::warn!("no dooot vectors received, channel is closed");
                break;
            }

            'outer: for (delivery, dooot) in recv_buffer.drain(..) {
                //group by name
                let dooot = dooot.into_iter().group_by(|a| a.get_dooot_name());

                for (dooot_name, dooot) in dooot.into_iter() {
                    let dooot = dooot.collect::<Vec<_>>();
                    log::debug!(
                        "sending dooot {dooot_name} message with {} dooots to {dooot_exchange_name}",
                        dooot.len(),
                    );
                    //we do a newline seperated json for clickhouse's JsonEachRow format
                    let bytes = dooot
                        .iter()
                        .map(|a| {
                            serde_json::to_string(a)
                                .unwrap_or_else(|_| panic!("failed to serialize dooot {:?}", a))
                        })
                        .join("\n")
                        .into_bytes();
                    let send_result = send_channel
                        .basic_publish(
                            &dooot_exchange_name,
                            dooot_name,
                            lapin::options::BasicPublishOptions::default(),
                            bytes.as_slice(),
                            lapin::BasicProperties::default(),
                        )
                        .await;
                    if let Err(e) = send_result {
                        log::error!("failed to send dooot message, nacking: {e:#?}");
                        delivery
                            .nack(lapin::options::BasicNackOptions::default())
                            .await
                            .expect("failed to nack message");
                        break 'outer;
                    }
                }
                log::trace!("acked message after sending dooot message");
                delivery
                    .ack(lapin::options::BasicAckOptions::default())
                    .await
                    .expect("failed to ack message");
            }
        }
        log::info!("dooot rabbit writer has ended");
        Ok(())
    }

    async fn create_dooot_consumer(&self) -> Result<()> {
        let consumer = self
            .create_consumer(
                "dooot".to_string(),
                self.queue_info.dooot_queue_name.clone(),
            )
            .await?;
        let data_writer = self.data_writer.as_ref().context("no data writer")?;

        //note this is somehow blocked on an active rabbit connection, thus the closing of the
        //connection in the rabbit_closer in the main method is what breaks out of here
        //I'm not clear on why the take_while works against the incoming queue but not the dooot queue
        let read_task = consumer
            .take_while(|_| {
                let is_term = self.term_signal_dooot.load(std::sync::atomic::Ordering::Relaxed);
                if is_term {
                    log::info!("received term signal, stopping dooot consumer");
                }
                future::ready(!is_term)
            })
            // .chunks(500) //todo make this configurable
            .for_each_concurrent(None, move |delivery| async move {
                log::debug!("received dooot message");
                // let delivery: Result<Vec<Delivery>, lapin::Error> = delivery.into_iter().collect();
                let delivery = delivery.expect("failed to receive dooot message");
                let dooot_strings = delivery.data.split(|a| *a == b'\n');
                let message = dooot_strings
                    .map(serde_json::from_slice)
                    .filter_ok(|d: &Dooot|d.get_proc_name().is_some())
                    .collect::<Result<Vec<Dooot>, _>>();
                match message {
                    Ok(dooots) => {
                        log::debug!("received dooots of length: {:#?}", dooots.len());
                        if dooots.is_empty() { //could be filtered out by proc_name requirement, we dont write everything to tsdb
                            delivery
                                .ack(BasicAckOptions::default())
                                .await
                                .expect("failed to ack message");
                        } else {
                            let result = data_writer.write_many(&dooots).await;
                            match result {
                                Ok(_) => {
                                    log::trace!("acked message after writing dooots");
                                    delivery
                                        .ack(BasicAckOptions::default())
                                    .await
                                    .expect("failed to ack message");
                                }
                                Err(e) => {
                                    log::error!("failed to write dooots; nacking messages: {e}");
                                    delivery
                                        .nack(BasicNackOptions::default())
                                        .await
                                    .expect("failed to nack message");
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let msg_string = String::from_utf8(delivery.data.clone()).unwrap_or_else(|_|"cant parse".to_string());
                        log::error!("failed to deserialize dooot message: {e:#?}. Msg value is {msg_string}");
                        delivery
                            .nack(BasicNackOptions::default())
                            .await
                            .expect("failed to nack message");
                    }
                }
            })
            .into_future();
        read_task.await;
        log::info!("dooot consumer has ended");
        Ok(())
    }

    async fn create_clickhouse_doooot_consumer(&self) -> Result<()> {
        let Some(ch_client) = &self.ch_client else {
            log::info!("No clickhouse client found, not writing to clickhouse");
            return Ok(());
        };
        let ch_data_writer = CHDataWriter::new(
            ch_client.clone(), // ok to clone. `Client` is actually a pool
            self.ch_period_bias_pct,
            self.rabbit.create_channel().await?,
            &self.queue_info,
            self.ch_max_flush_ms,
            self.term_signal_ch.clone(),
        );

        // Grossness
        let native_stake_event_task =
            ch_data_writer.make_inserter_task::<NativeStakeEventDooot>()?;
        let sol_transfer_task = ch_data_writer.make_inserter_task::<SolTransferEventDooot>()?;
        let spl_transfer_task = ch_data_writer.make_inserter_task::<TokenTransferEventDooot>()?;
        let spl_token_balance_task =
            ch_data_writer.make_inserter_task::<TokenBalanceUserDooot>()?;
        let supply_change_task = ch_data_writer.make_inserter_task::<MintSupplyGlobalDooot>()?;
        let mint_underlyings_task =
            ch_data_writer.make_inserter_task::<MintUnderlyingsGlobalDooot>()?;
        let swap_task = ch_data_writer.make_inserter_task::<SwapEventDooot>()?;
        let clob_fill_task = ch_data_writer.make_inserter_task::<ClobFillGlobalDooot>()?;
        let slot_stats_task = ch_data_writer.make_inserter_task::<SlotStatsGlobalDooot>()?;
        let token_missing_owner_task =
            ch_data_writer.make_inserter_task::<TokenMissingOwnerGlobalDooot>()?;
        let mint_metadata_task = ch_data_writer.make_inserter_task::<MintInfoDooot>()?;
        let account_metadata_task = ch_data_writer.make_inserter_task::<AccountInfoDooot>()?;
        // No NftActivity task
        let order_book_gstate_task = ch_data_writer.make_inserter_task::<ClobGlobalDooot>()?;
        let open_order_ustate_task = ch_data_writer.make_inserter_task::<ClobUserDooot>()?;
        let lending_gstate_task = ch_data_writer.make_inserter_task::<LendingGlobalDooot>()?;
        let lending_ustate_task = ch_data_writer.make_inserter_task::<LendingUserDooot>()?;
        let repeating_order_user_task =
            ch_data_writer.make_inserter_task::<RepeatingOrderUserDooot>()?;
        let wallet_claimable_balance_task =
            ch_data_writer.make_inserter_task::<ClaimableBalanceUserDooot>()?;
        let global_clmm_state_task = ch_data_writer.make_inserter_task::<ClmmGlobalDooot>()?;
        let user_clmm_state_task = ch_data_writer.make_inserter_task::<ClmmUserDooot>()?;
        let sol_balance_task = ch_data_writer.make_inserter_task::<SolBalanceUserDooot>()?;
        let liquidity_change_event_task =
            ch_data_writer.make_inserter_task::<LiquidityChangeEventDooot>()?;
        let managed_account_task =
            ch_data_writer.make_inserter_task::<ManagedAccountUserDooot>()?;
        let lp_info_gstate_task = ch_data_writer.make_inserter_task::<LPInfoDooot>()?;
        let dlmm_bin_array_task = ch_data_writer.make_inserter_task::<DlmmGlobalDooot>()?;
        let lp_user_dlmm_position_task = ch_data_writer.make_inserter_task::<DlmmUserDooot>()?;
        let farm_info_task = ch_data_writer.make_inserter_task::<FarmInfoDooot>()?;
        let gfarm_state_task = ch_data_writer.make_inserter_task::<FarmGlobalDooot>()?;
        let ufarm_state_task = ch_data_writer.make_inserter_task::<FarmUserDooot>()?;
        let oracle_price_task = ch_data_writer.make_inserter_task::<OraclePriceEventDooot>()?;
        let token_price_task = ch_data_writer.make_inserter_task::<TokenPriceGlobalDooot>()?;
        let reward_option_user_task =
            ch_data_writer.make_inserter_task::<RewardOptionUserDooot>()?;
        let vault_info_task = ch_data_writer.make_inserter_task::<VaultInfoDooot>()?;
        let clmm_tick_task = ch_data_writer.make_inserter_task::<ClmmTickGlobalDooot>()?;
        let subs_user_task = ch_data_writer.make_inserter_task::<SubscriptionUserDooot>()?;
        let subs_purchase_task =
            ch_data_writer.make_inserter_task::<SubscriptionPurchaseEventDooot>()?;
        let yield_brearing_task = ch_data_writer.make_inserter_task::<YieldBearingGlobalDooot>()?;
        let defituna_fusion_pool_global_task =
            ch_data_writer.make_inserter_task::<PsDefiTunaFusionPoolDooot>()?;
        let defituna_lending_position_user_task =
            ch_data_writer.make_inserter_task::<PsDefiTunaLendingPositionDooot>()?;
        let defituna_market_task = ch_data_writer.make_inserter_task::<PsDefiTunaMarketDooot>()?;
        let defituna_tuna_position_user_task =
            ch_data_writer.make_inserter_task::<PsDefiTunaTunaPositionDooot>()?;
        let defituna_vault_global_task =
            ch_data_writer.make_inserter_task::<PsDefiTunaVaultDooot>()?;
        let nx_lend_position_task = ch_data_writer.make_inserter_task::<PsNxLendPositionDooot>()?;
        let nx_leverage_margin_pool_task =
            ch_data_writer.make_inserter_task::<PsNxLeverageMarginPoolDooot>()?;
        let nx_lend_vsol_pool_task =
            ch_data_writer.make_inserter_task::<PsNxLendVSolPoolDooot>()?;
        let nx_leverage_margin_account_task =
            ch_data_writer.make_inserter_task::<PsNxLeverageMarginAccountDooot>()?;
        let nx_lend_solayer_pool_task =
            ch_data_writer.make_inserter_task::<PsNxLendSolayerPoolDooot>()?;
        let nx_leverage_jupiter_account_task =
            ch_data_writer.make_inserter_task::<PsNxLeverageJupiterAccountDooot>()?;
        let nx_lend_lending_account_task =
            ch_data_writer.make_inserter_task::<PsNxLendLendingAccountDooot>()?;
        let nx_lend_lending_pool_task =
            ch_data_writer.make_inserter_task::<PsNxLendLendingPoolDooot>()?;
        let nx_lend_vsol_position_task =
            ch_data_writer.make_inserter_task::<PsNxLendVSolPositionDooot>()?;
        let nx_lend_fragmetric_pool_task =
            ch_data_writer.make_inserter_task::<PsNxLendFragmetricPoolDooot>()?;
        let nx_lend_fragmetric_user_task =
            ch_data_writer.make_inserter_task::<PsNxLendFragmetricUserDooot>()?;

        tokio::select! {
            _ = native_stake_event_task => {
                log::info!("Native stake event task finished");
            }
            _ = sol_transfer_task => {
                log::info!("Sol transfer task finished");
            }
            _ = spl_transfer_task => {
                log::info!("Spl transfer task finished");
            }
            _ = spl_token_balance_task => {
                log::info!("Spl token balance task finished");
            }
            _ = supply_change_task => {
                log::info!("Supply change task finished");
            }
            _ = mint_underlyings_task => {
                log::info!("Mint underlyings task finished");
            }
            _ = swap_task => {
                log::info!("Swap task finished");
            }
            _ = clob_fill_task => {
                log::info!("Clob fill task finished");
            }
            _ = slot_stats_task => {
                log::info!("Slot stats task finished");
            }
            _ = token_missing_owner_task => {
                log::info!("Token missing owner task finished");
            }
            _ = mint_metadata_task => {
                log::info!("Mint metadata task finished");
            }
            _ = account_metadata_task => {
                log::info!("Account metadata task finished");
            }
            _ = order_book_gstate_task => {
                log::info!("Order book gstate task finished");
            }
            _ = open_order_ustate_task => {
                log::info!("Open order ustate task finished");
            }
            _ = lending_gstate_task => {
                log::info!("Lending gstate task finished");
            }
            _ = lending_ustate_task => {
                log::info!("Lending ustate task finished");
            }
            _ = repeating_order_user_task => {
                log::info!("Repeating order user task finished");
            }
            _ = wallet_claimable_balance_task => {
                log::info!("Wallet claimable balance task finished");
            }
            _ = global_clmm_state_task => {
                log::info!("Global clmm state task finished");
            }
            _ = managed_account_task => {
                log::info!("Managed account task finished");
            }
            _ = user_clmm_state_task => {
                log::info!("User clmm state task finished");
            }
            _ = sol_balance_task => {
                log::info!("Sol balance task finished");
            }
            _ = liquidity_change_event_task => {
                log::info!("Liquidity change event task finished");
            }
            _ = lp_info_gstate_task => {
                log::info!("Lp info gstate task finished");
            }
            _ = dlmm_bin_array_task => {
                log::info!("Dlmm bin array task finished");
            }
            _ = lp_user_dlmm_position_task => {
                log::info!("Lp user dlmm position task finished");
            }
            _ = farm_info_task => {
                log::info!("Farm info task finished");
            }
            _ = gfarm_state_task => {
                log::info!("GFarm state task finished");
            }
            _ = ufarm_state_task => {
                log::info!("UFarm state task finished");
            }
            _ = oracle_price_task => {
                log::info!("Oracle price task finished");
            }
            _ = token_price_task => {
                log::info!("Token price task finished");
            }
            _ = reward_option_user_task => {
                log::info!("Reward option user task finished");
            }
            _ = vault_info_task => {
                log::info!("Vault info task finished");
            }
            _ = clmm_tick_task => {
                log::info!("Clmm tick task finished");
            }
             _ = subs_user_task => {
                log::info!("Subscription user task finished");
            }
            _ = subs_purchase_task => {
                log::info!("Subscription purchase task finished");
            }
            _ = yield_brearing_task => {
                log::info!("Yield bearing task finished");
            }
            _ = defituna_fusion_pool_global_task => {
                log::info!("DefiTuna fusion pool global task finished");
            }
            _ = defituna_lending_position_user_task => {
                log::info!("DefiTuna lending position user task finished");
            }
            _ = defituna_market_task => {
                log::info!("DefiTuna market task finished");
            }
            _ = defituna_tuna_position_user_task => {
                log::info!("DefiTuna tuna position user task finished");
            }
            _ = defituna_vault_global_task => {
                log::info!("DefiTuna vault global task finished");
            }
            _ = nx_lend_position_task => {
                log::info!("Nx Lend Position task finished");
            }
            _ = nx_leverage_margin_pool_task => {
                log::info!("Nx Leverage Margin Pool task finished");
            }
            _ = nx_lend_vsol_pool_task => {
                log::info!("Nx Lend VSol Pool task finished");
            }
            _ = nx_leverage_margin_account_task => {
                log::info!("Nx Leverage Margin Account task finished");
            }
            _ = nx_lend_solayer_pool_task => {
                log::info!("Nx Lend Solayer Pool task finished");
            }
            _ = nx_leverage_jupiter_account_task => {
                log::info!("Nx Leverage Jupiter Account task finished");
            }
            _ = nx_lend_lending_account_task => {
                log::info!("Nx Lend Lending Account task finished");
            }
            _ = nx_lend_lending_pool_task => {
                log::info!("Nx Lend Lending Pool task finished");
            }
            _ = nx_lend_vsol_position_task => {
                log::info!("Nx Lend VSol Position task finished");
            }
            _ = nx_lend_fragmetric_pool_task => {
                log::info!("Nx Lend Fragmetric Pool task finished");
            }
            _ = nx_lend_fragmetric_user_task => {
                log::info!("Nx Lend Fragmetric User task finished");
            }
        }
        Ok(())
    }

    async fn parser_entrypoint(
        parser_manager: &ParserManager,
        message: Message,
        cache_manager: CacheInstance,
        step_utils: &StepUtils,
    ) -> Result<Vec<Dooot>> {
        // Initialize return value
        let mut dooot: Vec<Dooot> = vec![];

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

                let block_time = block_time.context("tx has no block time")?;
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
                    meta.context("failed to get meta")?,
                    slot,
                ) {
                    Ok(value) => value,

                    // May not be able to standardize or decode transaction.
                    // Not parsable, so return empty dooot.
                    Err(_empty_dooot) => {
                        return Err(anyhow::anyhow!("failed to decode transaction"))
                    }
                };

                log::trace!(
                    "decoded transaction: {}",
                    decoded_transaction.get_signature()
                );
                for parser in parser_manager.get_parsers_for_transaction(&decoded_transaction) {
                    let parser_name = parser.get_name();
                    let cache = cache_manager.as_ref();

                    let parser_result = parser
                        .invoke(&decoded_transaction, &mut dooot, cache, step_utils)
                        .await;
                    match parser_result {
                        Ok(_) => {
                            //metrics for each dooot generated
                            for s in dooot.iter() {
                                metrics::increment_counter!("Generated", "Dooot" => s.get_dooot_name());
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
                    .invoke(ss, &mut dooot)?
            }

            // Other message types
            Message::BlockMetadataNotify(_)
            | Message::SlotStatusNotify(_)
            | Message::InstructionNotify(_)
            | Message::AccountUpdate(_) => {
                log::error!("ignoring other");
            }
        }

        Ok(dooot)
    }
}
