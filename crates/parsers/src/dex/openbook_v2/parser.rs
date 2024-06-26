use core::f64;
use std::{collections::HashMap, slice::Iter, sync::Arc};

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use borsh::BorshDeserialize;
use chrono::NaiveDateTime;
use log::debug;
use rust_decimal::{prelude::*, Decimal, MathematicalOps};
use step_ingestooor_idl_gens::openbook_v2_gen::{
    AnyNode, BookSide, EventUnion, FillLog, InstructionUnion, Market, OpenOrdersAccount,
};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        ClobFillSchema, OpenOrderUStateSchema, OrderBookGStateSchema, OrderBookSchemaEntry, Schema,
    },
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{events::get_program_events_from_logs, util_fns::get_partially_decoded_variant},
};
use tokio::sync::Mutex;

use crate::TransactionParserFilter;

use super::types::LeafNode;

pub const OPENBOOK_V2_PROGRAM: &str = "opnb2LAfJYbRMAHHvqjCwQxanZn7ReEHp1k81EohpZb";

pub struct OpenbookV2;

#[async_trait]
impl crate::TransactionParserTrait for OpenbookV2 {
    fn get_name(&self) -> &'static str {
        "Openbook v2"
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
    ) -> Result<()> {
        println!("INVOKE =========== Openbook v2");
        debug!("INCOMING OPENBOOK V2 PARSER");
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
            let market: Market =
                decoded_transaction.fetch_and_parse_account(&market_pubkey, "Market", "FillLog")?;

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
            println!("maker_fee {} taker_fee {} fill_maker_fee {} fill_taker_fee {} base_decimals {} quote_decimals {} base_lots {} quote lots {}", maker_fee, taker_fee, fill.maker_fee, fill.taker_fee_ceil, base_decimals, quote_decimals, base_size_lots, quote_size_lots);

            let clob = ClobFillSchema {
                price,
                base_qty: converted_quantity,
                maker_fee,
                referral_fee: 0.0,
                taker_fee,
                base_mint_pubkey: market.base_mint.to_string(),
                maker_pubkey: fill.maker.to_string(),
                program_id: 1, //todo
                buy_side,
                market_pubkey,
                quote_mint_pubkey: market.quote_mint.to_string(),
                taker_pubkey: fill.taker.to_string(),
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                referrer_pubkey: None,
            };
            schema.push(Schema::ClobFill(clob));
            println!(
                "clob fill sig {:?} schema : {:#?} ",
                decoded_transaction.get_signature(),
                schema
            );
        }

        // Using a cache to store specific matches so we don't process more than once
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
            let mut user_order_acc_pubkey: Option<&str> = None;
            let bids_pubkey: &str;
            let asks_pubkey: &str;
            let market: Market;
            let bids: BookSide;
            let asks: BookSide;

            match ix_decoded {
                InstructionUnion::PlaceTakeOrder(_) => {
                    market_pubkey = &part_dec.accounts[2];
                    bids_pubkey = &part_dec.accounts[4];
                    asks_pubkey = &part_dec.accounts[5];
                    // TODO this actually isn't available all the time
                    // how do i update the orderbook if i don't have the maker's pubkey?
                    // let maker_user_open_orders_pubkey = &part_dec.accounts[16];
                    ix = "PlaceTakeOrder";
                    // in this case we are only interested in the maker's orders?
                    // let maker_pubkey = maker_user_open_orders.owner.to_string();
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
            market = decoded_transaction.fetch_and_parse_account(market_pubkey, "Market", ix)?;
            bids = decoded_transaction.fetch_and_parse_account(bids_pubkey, "Bids", ix)?;
            asks = decoded_transaction.fetch_and_parse_account(asks_pubkey, "Asks", ix)?;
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
                &market_pubkey,
                &base_mint,
                &quote_mint,
                bids_orders,
                asks_orders,
                &mut processed_cache,
            )?;

            if let Some(user_oo) = user_open_order {
                self.submit_user_order(schema, user_oo, &mut processed_cache)?;
            }

            println!(
                "schema {:#?} ix : {:#?} sig: {}",
                schema,
                ix,
                decoded_transaction.get_signature()
            );
        }

        Ok(())
    }
}

impl OpenbookV2 {
    // set the global books bid or ask orders & the user's open orders.
    // This won't get all the user's open orders accounts. Only the open order acc passed in to the instruction.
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
        let bid_tree = bid_side.nodes.nodes.iter();
        let asks_tree = asks_side.nodes.nodes.iter();

        self.process_nodes(
            bid_tree,
            market,
            g_bids_side_orders,
            open_order_acc,
            &mut user_bids,
            true,
        )?;
        self.process_nodes(
            asks_tree,
            market,
            g_asks_side_orders,
            open_order_acc,
            &mut user_asks,
            false,
        )?;

        if let Some(open_order_acc) = open_order_acc {
            user_bids.sort_by(|a, b| b.price.cmp(&a.price));
            user_asks.sort_by(|a, b| a.price.cmp(&b.price));
            let user_account: OpenOrdersAccount = decoded_transaction.fetch_and_parse_account(
                open_order_acc,
                "user open order",
                "set_order_book",
            )?;
            let open_order = OpenOrderUStateSchema {
                time,
                program_id: 1,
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

    pub fn process_nodes(
        &self,
        tree_iter: Iter<AnyNode>,
        market: &Market,
        global_side_orders: &mut Vec<OrderBookSchemaEntry>,
        open_order_acc: Option<&str>,
        user_orders: &mut Vec<OrderBookSchemaEntry>,
        is_bid: bool,
    ) -> Result<()> {
        for node in tree_iter {
            let leaf = LeafNode::try_from_slice(&node.data)?;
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

            // owner is the open orders account
            let open_order_leaf_acc = leaf.owner.to_string();
            let global_entry = OrderBookSchemaEntry {
                price,
                quantity: converted_quantity.try_into()?,
            };
            global_side_orders.push(global_entry);
            if open_order_acc == Some(&open_order_leaf_acc) {
                let entry = OrderBookSchemaEntry {
                    price,
                    quantity: converted_quantity.try_into()?,
                };
                user_orders.push(entry);
            }
        }

        if is_bid {
            global_side_orders.sort_by(|a, b| b.price.cmp(&a.price));
        } else {
            global_side_orders.sort_by(|a, b| a.price.cmp(&b.price));
        }

        Ok(())
    }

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
            program_id: 1, //TODO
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

#[cfg(test)]
mod tests {
    use std::fs;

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

        let mut schema = vec![];
        let parser = OpenbookV2;

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc)
            .await
            .unwrap();

        println!("schema {:?}", schema);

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
                assert_eq!(clob.program_id, 1);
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

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc)
            .await
            .unwrap();

        println!("schema {:#?}", schema);

        assert_eq!(schema.len(), 1);
        // first event
    }
}
