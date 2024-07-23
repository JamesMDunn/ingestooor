use core::f64;
use std::{
    collections::HashMap,
    sync::{mpsc::SyncSender, Arc},
};

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use borsh::BorshDeserialize;
use chrono::NaiveDateTime;
use log::{debug, info};
use rust_decimal::{prelude::*, Decimal, MathematicalOps};
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::openbook_v2_gen::{
    EventUnion, FillLog, InstructionUnion, Market, OpenOrdersAccount,
};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        ClobFillSchema, OpenOrderUStateSchema, OrderBookGStateSchema, OrderBookSchemaEntry, Schema,
    },
    trait_defs::{
        cache::CacheLike,
        transaction::{TransactionLike, TxAccountInfoStage},
    },
    utils::{
        events::get_program_events_from_logs,
        step_utils::StepUtils,
        util_fns::{get_partially_decoded_variant, zerocopy_data},
    },
};
use tokio::sync::Mutex;

use crate::{
    state_source::{AccountProvider, StateSource},
    TransactionParserFilter,
};

use super::bookside::{BookSide, BookSideIterItem};

pub const OPENBOOK_V2_PROGRAM: &str = "opnb2LAfJYbRMAHHvqjCwQxanZn7ReEHp1k81EohpZb";

pub struct OpenbookV2;

#[async_trait]
impl crate::TransactionParserTrait for OpenbookV2 {
    fn get_name(&self) -> &'static str {
        "OpenbookV2"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            OPENBOOK_V2_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let fills =
            get_program_events_from_logs(decoded_transaction.get_logs(), OPENBOOK_V2_PROGRAM)
                .iter()
                .filter_map(|e| {
                    EventUnion::try_from_slice(e).ok().and_then(|eu| match eu {
                        EventUnion::FillLog(fill_log) => Some(fill_log),
                        _ => None,
                    })
                })
                .collect::<Vec<FillLog>>();

        for fill in &fills {
            let market_pubkey = fill.market.to_string();
            let market: Market = decoded_transaction.get_account_data_parsed_borsh(
                &market_pubkey,
                "Market",
                "FillLog",
                TxAccountInfoStage::Post,
                None,
            )?;

            let base_decimals = market.base_decimals as u32;
            let quote_decimals = market.quote_decimals as u32;

            let quote_size_lots = Decimal::from(market.quote_lot_size);
            let base_size_lots = Decimal::from(market.base_lot_size);
            let exponent = base_decimals as i64 - quote_decimals as i64;
            let factor = Decimal::new(10, 0).powi(exponent);
            let tick_size = factor * quote_size_lots / base_size_lots;
            let price_dec = Decimal::from(fill.price) * tick_size;
            let price = price_dec
                .to_f64()
                .ok_or_else(|| anyhow!("Failed to convert price decimal to f64"))?;
            let base_decimals_big = 10u64.pow(market.base_decimals as u32);
            let converted_quantity =
                fill.quantity as f64 * market.base_lot_size as f64 / base_decimals_big as f64;
            let buy_side = fill.taker_side == 1;
            let maker_fee = fill.maker_fee as f64 / 100000.0;
            let taker_fee = fill.taker_fee_ceil as f64 / 100000.0;

            let clob = ClobFillSchema {
                price,
                base_qty: converted_quantity,
                maker_fee,
                referral_fee: 0.0,
                taker_fee,
                base_mint_pubkey: market.base_mint.to_string(),
                maker_pubkey: fill.maker.to_string(),
                program_id: 3200240,
                buy_side,
                market_pubkey,
                quote_mint_pubkey: market.quote_mint.to_string(),
                taker_pubkey: fill.taker.to_string(),
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                referrer_pubkey: None,
            };
            schema.push(Schema::ClobFill(clob));
        }

        // Using a tx wide cache to store specific accounts so we don't process more than once
        let mut processed_cache: HashMap<String, bool> = HashMap::new();

        for ix in decoded_transaction.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            if part_dec.program_id != OPENBOOK_V2_PROGRAM {
                continue;
            }

            let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
            let ix_decoded = match InstructionUnion::try_from_slice(&ix_bytes) {
                Ok(union) => union,
                Err(_) => {
                    log::warn!(
                        "Unknown ix variant for Openbook v2. Bytes: {:?} Sig: {}",
                        &ix_bytes[..8],
                        decoded_transaction.get_signature(),
                    );
                    continue;
                }
            };

            let ix: &str;
            let market_pubkey: &str;
            let user_order_acc_pubkey: Option<&str>;
            let bids_pubkey: &str;
            let asks_pubkey: &str;

            match ix_decoded {
                InstructionUnion::PlaceTakeOrder(_) => {
                    market_pubkey = &part_dec.accounts[2];
                    bids_pubkey = &part_dec.accounts[4];
                    asks_pubkey = &part_dec.accounts[5];
                    // this isn't available all the time but if it does, lets update the makers
                    // order
                    user_order_acc_pubkey = part_dec.accounts.get(16).map(|x| x.as_str());
                    ix = "PlaceTakeOrder";
                }
                InstructionUnion::PlaceOrder(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[4];
                    bids_pubkey = &part_dec.accounts[5];
                    asks_pubkey = &part_dec.accounts[6];
                    ix = "PlaceOrder";
                }
                InstructionUnion::PlaceOrders(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[5];
                    bids_pubkey = &part_dec.accounts[6];
                    asks_pubkey = &part_dec.accounts[7];
                    ix = "PlaceOrders";
                }
                InstructionUnion::CancelAllAndPlaceOrders(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[5];
                    bids_pubkey = &part_dec.accounts[6];
                    asks_pubkey = &part_dec.accounts[7];
                    ix = "CancelAllAndPlaceOrders";
                }
                InstructionUnion::EditOrder(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[4];
                    bids_pubkey = &part_dec.accounts[5];
                    asks_pubkey = &part_dec.accounts[6];
                    ix = "EditOrder";
                }
                InstructionUnion::EditOrderPegged(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[4];
                    bids_pubkey = &part_dec.accounts[5];
                    asks_pubkey = &part_dec.accounts[6];
                    ix = "EditOrderPegged";
                }
                InstructionUnion::CancelOrder(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[2];
                    bids_pubkey = &part_dec.accounts[3];
                    asks_pubkey = &part_dec.accounts[4];
                    ix = "CancelOrder";
                }
                InstructionUnion::CancelAllOrders(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[2];
                    bids_pubkey = &part_dec.accounts[3];
                    asks_pubkey = &part_dec.accounts[4];
                    ix = "CancelAllOrders";
                }
                InstructionUnion::CancelOrderByClientOrderId(_) => {
                    user_order_acc_pubkey = Some(&part_dec.accounts[1]);
                    market_pubkey = &part_dec.accounts[2];
                    bids_pubkey = &part_dec.accounts[3];
                    asks_pubkey = &part_dec.accounts[4];
                    ix = "CancelOrderByClientOrderId";
                }
                // InstructionUnion::CreateMarket(_) => {
                // //this is only needed if we use a new lookup table for clob markets
                //     market_pubkey = &part_dec.accounts[0];
                //     bids_pubkey = &part_dec.accounts[2];
                //     asks_pubkey = &part_dec.accounts[3];
                //     ix = "CreateMarket";
                //     // do a createMarketSchema?
                // }
                // InstructionUnion::Deposit(_) => {
                //     //todo check this 0 acc
                //     let user_signer = &part_dec.accounts[0];
                //     let user_order_acc_pubkey = &part_dec.accounts[3];
                //     let market_pubkey = &part_dec.accounts[4];
                // }
                // InstructionUnion::Refill(_) => {}
                // InstructionUnion::SettleFunds(_) => {
                //     let user_signer = &part_dec.accounts[0];
                //     let user_order_acc_pubkey = &part_dec.accounts[3];
                //     let market_pubkey = &part_dec.accounts[4];
                // }
                // InstructionUnion::SettleFundsExpired(_) => {}
                // InstructionUnion::PruneOrders(_) => {
                //     let user_order_acc_pubkey = &part_dec.accounts[1];
                //     let market_pubkey = &part_dec.accounts[2];
                //     let bids_pubkey = &part_dec.accounts[3];
                //     let asks_pubkey = &part_dec.accounts[4];
                // }
                _ => continue,
            }
            let market: Market = decoded_transaction.get_account_data_parsed_borsh(
                market_pubkey,
                "Market",
                ix,
                TxAccountInfoStage::Post,
                None,
            )?;

            let bids: Box<BookSide> = decoded_transaction.get_account_data_parsed_zerocopy(
                bids_pubkey,
                "Bids",
                ix,
                TxAccountInfoStage::Post,
                None,
            )?;

            let asks: Box<BookSide> = decoded_transaction.get_account_data_parsed_zerocopy(
                asks_pubkey,
                "Asks",
                ix,
                TxAccountInfoStage::Post,
                None,
            )?;

            let base_mint = market.base_mint.to_string();
            let quote_mint = market.quote_mint.to_string();
            let mut bids_orders: Vec<OrderBookSchemaEntry> = vec![];
            let mut asks_orders: Vec<OrderBookSchemaEntry> = vec![];

            let user_open_order = self.set_order_book_orders(
                decoded_transaction,
                &bids,
                &asks,
                decoded_transaction.get_blocktime_as_naive_datetime()?,
                user_order_acc_pubkey,
                market_pubkey,
                &market,
                &mut bids_orders,
                &mut asks_orders,
            )?;

            self.submit_global_book(
                schema,
                decoded_transaction.get_blocktime_as_naive_datetime()?,
                market_pubkey,
                &base_mint,
                &quote_mint,
                bids_orders,
                asks_orders,
                &mut processed_cache,
            )?;

            if let Some(user_oo) = user_open_order {
                self.submit_user_order(schema, user_oo, &mut processed_cache)?;
            }
        }

        Ok(())
    }
}

impl OpenbookV2 {
    // set the global books bid or ask orders & the user's open orders.
    // This won't get all the user's open orders accounts. Only the open order acc passed in to the instruction.
    #[allow(clippy::too_many_arguments)]
    pub fn set_order_book_orders(
        &self,
        decoded_transaction: &impl TransactionLike,
        bid_side: &BookSide,
        asks_side: &BookSide,
        time: NaiveDateTime,
        open_order_acc: Option<&str>,
        market_pubkey: &str,
        market: &Market,
        g_bids_side_orders: &mut Vec<OrderBookSchemaEntry>,
        g_asks_side_orders: &mut Vec<OrderBookSchemaEntry>,
    ) -> Result<Option<OpenOrderUStateSchema>> {
        let mut user_bids: Vec<OrderBookSchemaEntry> = vec![];
        let mut user_asks: Vec<OrderBookSchemaEntry> = vec![];
        let now_ts = time.timestamp() as u64;

        let bid_tree = bid_side.iter_valid(now_ts, None);
        let asks_tree = asks_side.iter_valid(now_ts, None);

        self.process_nodes(
            bid_tree,
            market,
            g_bids_side_orders,
            open_order_acc,
            &mut user_bids,
            None,
        )?;
        self.process_nodes(
            asks_tree,
            market,
            g_asks_side_orders,
            open_order_acc,
            &mut user_asks,
            None,
        )?;

        if let Some(open_order_acc) = open_order_acc {
            let user_account: OpenOrdersAccount = decoded_transaction
                .get_account_data_parsed_borsh(
                    open_order_acc,
                    "user open order",
                    "set_order_book_orders",
                    TxAccountInfoStage::Post,
                    None,
                )?;
            let open_order = OpenOrderUStateSchema {
                time,
                program: OPENBOOK_V2_PROGRAM.to_string(),
                owner: user_account.owner.to_string(),
                account: open_order_acc.to_string(),
                market: market_pubkey.to_string(),
                bids: user_bids,
                asks: user_asks,
                base_mint: market.base_mint.to_string(),
                quote_mint: market.quote_mint.to_string(),
            };
            return Ok(Some(open_order));
        }

        Ok(None)
    }

    pub fn process_nodes<'a>(
        &self,
        tree_iter: impl Iterator<Item = BookSideIterItem<'a>>,
        market: &Market,
        global_side_orders: &mut Vec<OrderBookSchemaEntry>,
        open_order_acc: Option<&str>,
        user_orders: &mut Vec<OrderBookSchemaEntry>,
        skip_global_order_push: Option<bool>,
    ) -> Result<()> {
        let skip_push = skip_global_order_push.unwrap_or(false);
        for node in tree_iter {
            let leaf = node.node;
            let quantity = leaf.quantity as f64;
            if quantity == 0.0 {
                continue;
            }
            let base_decimals = market.base_decimals as u32;
            let quote_decimals = market.quote_decimals as u32;

            let quote_size_lots = Decimal::from(market.quote_lot_size);
            let base_size_lots = Decimal::from(market.base_lot_size);
            let exponent = base_decimals as i64 - quote_decimals as i64;
            let factor = Decimal::new(10, 0).powi(exponent);
            let tick_size = factor * quote_size_lots / base_size_lots;
            let price = Decimal::from(leaf.price_data()) * tick_size;

            let base_decimals_big = 10u64.pow(market.base_decimals as u32);
            let converted_quantity =
                quantity * market.base_lot_size as f64 / base_decimals_big as f64;

            // Skip only during a state intialization as would have the state of this book
            // in 1 iteration
            if !skip_push {
                let global_entry = OrderBookSchemaEntry {
                    price,
                    quantity: converted_quantity.try_into()?,
                };
                global_side_orders.push(global_entry);
            }

            // owner is the open orders account
            let open_order_leaf_acc = leaf.owner.to_string();
            if open_order_acc == Some(&open_order_leaf_acc) {
                let entry = OrderBookSchemaEntry {
                    price,
                    quantity: converted_quantity.try_into()?,
                };
                user_orders.push(entry);
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_global_book(
        &self,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        time: NaiveDateTime,
        market: &str,
        base_mint: &str,
        quote_mint: &str,
        bids: Vec<OrderBookSchemaEntry>,
        asks: Vec<OrderBookSchemaEntry>,
        cache: &mut HashMap<String, bool>,
    ) -> Result<()> {
        if cache.contains_key(market) {
            return Ok(());
        }
        cache.insert(market.to_owned(), true);

        schema.push(Schema::OrderBook(OrderBookGStateSchema {
            program: OPENBOOK_V2_PROGRAM.to_string(),
            time,
            market: market.to_string(),
            bids,
            asks,
            quote_mint: quote_mint.to_string(),
            base_mint: base_mint.to_string(),
        }));
        Ok(())
    }

    pub fn submit_user_order(
        &self,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        open_order: OpenOrderUStateSchema,
        cache: &mut HashMap<String, bool>,
    ) -> Result<()> {
        if cache.contains_key(&open_order.account) {
            return Ok(());
        }
        cache.insert(open_order.account.to_owned(), true);
        schema.push(Schema::OpenOrder(open_order));
        Ok(())
    }
}

impl StateSource for OpenbookV2 {
    fn get_name(&self) -> &'static str {
        "OpenbookV2"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) {
        info!("begin get state for Openbook v2");
        let disc_market = &solana_sdk::hash::hash("account:Market".as_bytes()).to_bytes()[0..8];
        let disc_bookside = [72, 44, 225, 141, 178, 130, 97, 57];
        let disc_open_orders = [255, 194, 78, 123, 16, 105, 208, 165];

        let program_id = Pubkey::from_str(OPENBOOK_V2_PROGRAM).unwrap();

        let all_accounts = acct_provider.program_accounts(program_id, None);
        let block_time = acct_provider.get_block_time();
        let time = NaiveDateTime::from_timestamp_opt(block_time, 0).unwrap();
        let now_ts = time.timestamp() as u64;

        let mut markets: HashMap<String, Market> = HashMap::new();
        let mut book_sides: HashMap<String, Box<BookSide>> = HashMap::new();
        // open_orders is market_string -> Hashmap<(OO String, OpenOrdersAccount)>
        let mut open_orders: HashMap<String, HashMap<String, OpenOrdersAccount>> = HashMap::new();

        for acc in all_accounts {
            let account_data = acc.account.data();
            if account_data.len() < 8 {
                continue;
            }
            let (acc_disc, mut data) = account_data.split_at(8);
            if acc_disc == disc_market {
                debug!("found openbook market account {}", acc.pubkey.to_string());
                let market: Market = Market::deserialize(&mut data).unwrap();
                markets.insert(acc.pubkey.to_string(), market);
            } else if acc_disc == disc_bookside {
                debug!("found openbook BookSide account");
                let book_side: Box<BookSide> =
                    zerocopy_data::<BookSide>(data.to_vec(), Some(0)).unwrap();
                book_sides.insert(acc.pubkey.to_string(), book_side);
            } else if acc_disc == disc_open_orders {
                debug!("found openbook OpenOrdersAccount account");
                let open_order: OpenOrdersAccount =
                    OpenOrdersAccount::deserialize(&mut data).unwrap();
                let market = open_order.market.to_string();
                debug!("OpenOrdersAccount market: {}", market);
                open_orders
                    .entry(market)
                    .or_default()
                    .insert(acc.pubkey.to_string(), open_order);
            }
        }

        for (market_acc, market) in markets.iter() {
            let mut submitted_g_state = false;
            let bids_key = market.bids.to_string();
            let asks_key = market.asks.to_string();
            let base_mint = market.base_mint.to_string();
            let quote_mint = market.quote_mint.to_string();
            let Some(bids) = book_sides.get(&bids_key) else {
                debug!(
                    "This bids branch shouldn't hit with a full snapshot {}",
                    bids_key
                );
                continue;
            };
            let Some(asks) = book_sides.get(&asks_key) else {
                debug!(
                    "This asks branch shouldn't hit with a full snapshot {}",
                    asks_key
                );
                continue;
            };
            let Some(market_open_orders) = open_orders.get(market_acc) else {
                // this branch will hit likely due to markets exist but not one open order.
                // that is fine. The market will get created once there are orders during realtime.
                debug!("Unable to get open orders from market: {}", market_acc);
                continue;
            };

            for (open_order_key, open_order) in market_open_orders.iter() {
                let mut g_bids: Vec<OrderBookSchemaEntry> = vec![];
                let mut g_asks: Vec<OrderBookSchemaEntry> = vec![];
                let mut user_bids: Vec<OrderBookSchemaEntry> = vec![];
                let mut user_asks: Vec<OrderBookSchemaEntry> = vec![];
                let bid_tree = bids.iter_valid(now_ts, None);
                let asks_tree = asks.iter_valid(now_ts, None);
                debug!("market-account {}-{}", market_acc, open_order_key);
                self.process_nodes(
                    bid_tree,
                    market,
                    &mut g_bids,
                    Some(open_order_key),
                    &mut user_bids,
                    Some(submitted_g_state),
                )
                .expect("expected to process bids");
                self.process_nodes(
                    asks_tree,
                    market,
                    &mut g_asks,
                    Some(open_order_key),
                    &mut user_asks,
                    Some(submitted_g_state),
                )
                .expect("expected to process asks");

                let open_order = OpenOrderUStateSchema {
                    time,
                    program: OPENBOOK_V2_PROGRAM.to_string(),
                    owner: open_order.owner.to_string(),
                    account: open_order_key.to_string(),
                    market: market_acc.to_string(),
                    bids: user_bids,
                    asks: user_asks,
                    base_mint: market.base_mint.to_string(),
                    quote_mint: market.quote_mint.to_string(),
                };

                tx.send(Schema::OpenOrder(open_order)).unwrap();

                if !submitted_g_state {
                    let global_book = OrderBookGStateSchema {
                        program: OPENBOOK_V2_PROGRAM.to_string(),
                        time,
                        market: market_acc.to_string(),
                        bids: g_bids,
                        asks: g_asks,
                        quote_mint: quote_mint.to_string(),
                        base_mint: base_mint.to_string(),
                    };
                    tx.send(Schema::OrderBook(global_book)).unwrap();
                    submitted_g_state = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, schema::Schema,
        structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn openbook_v2_consume_events() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/openbook_v2/consume_events.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut schema = vec![];
        let parser = OpenbookV2;

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 1);
        // first event
        let first_event = schema.get(0).unwrap();
        match first_event {
            Schema::ClobFill(clob) => {
                assert_eq!(clob.base_qty, 27508.82);
                assert_eq!(clob.price, 0.0022);
                assert_eq!(clob.buy_side, true);
                assert_eq!(
                    clob.base_mint_pubkey,
                    "PRSMNsEPqhGVCH1TtWiJqPjJyh2cKrLostPZTNy1o5x"
                );
                assert_eq!(
                    clob.quote_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(
                    clob.taker_pubkey,
                    "benRLpbWCL8P8t51ufYt522419hGF5zif3CqgWGbEUm"
                );
                assert_eq!(
                    clob.maker_pubkey,
                    "4GmzR9Loo2MGsfR7g4QuCXvWa7YRQ8pcP5VBREaG3smc"
                );
                assert_eq!(clob.program_id, 3200240);
                assert_eq!(
                    clob.market_pubkey,
                    "G6veo6MpQXc9vbM6p3wcRYyBee2na1uuD9y6CT1ZRgjw"
                );
                assert_eq!(clob.referrer_pubkey, None);
            }
            _ => (),
        }
    }

    #[tokio::test]
    async fn openbook_v2_place_order() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/openbook_v2/place_order.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let mut schema = vec![];
        let parser = OpenbookV2;

        let step_utils = Rc::new(StepUtils::new(None));

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 2);
    }

    #[tokio::test]
    async fn openbook_v2_place_take_order() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/openbook_v2/place_take_order.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let mut schema = vec![];
        let parser = OpenbookV2;

        let step_utils = Rc::new(StepUtils::new(None));

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        let global_schema = schema.get(1).unwrap();
        // maker
        let user_schema = schema.get(2).unwrap();

        assert_eq!(schema.len(), 3);

        let quantity_one = "1256928.87";
        let quantity_two = "0.08";

        match user_schema {
            Schema::OpenOrder(open_order) => {
                assert_eq!(
                    open_order.owner,
                    "5Cebzty8iwgAUx9jyfZVAT2iMvXBECLwEVgT6T8KYmvS"
                );
                assert_eq!(
                    open_order.account,
                    "HNrdSGVvu6e8UjwA9KbLPe5JBqmVUgq9eZDxR3TYNTLe"
                );
                assert_eq!(open_order.bids[0].quantity.to_string(), quantity_one);
                assert_eq!(open_order.bids[1].quantity.to_string(), quantity_two);
            }
            _ => (),
        }
        match global_schema {
            Schema::OpenOrder(open_order) => {
                assert_eq!(
                    open_order.owner,
                    "5Cebzty8iwgAUx9jyfZVAT2iMvXBECLwEVgT6T8KYmvS"
                );
                assert_eq!(
                    open_order.account,
                    "HNrdSGVvu6e8UjwA9KbLPe5JBqmVUgq9eZDxR3TYNTLe"
                );
                assert_eq!(open_order.bids[0].quantity.to_string(), quantity_one);
                assert_eq!(open_order.bids[1].quantity.to_string(), quantity_two);
            }
            _ => (),
        }
    }
}
