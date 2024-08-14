use core::f64;
use std::{collections::HashMap, sync::Arc};

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use chrono::NaiveDateTime;
use rust_decimal::{Decimal, MathematicalOps};
use step_ingestooor_idl_gens::openbook_v2_gen::{Market, OpenOrdersAccount};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{OpenOrderUStateSchema, OrderBookGStateSchema, OrderBookSchemaEntry, Schema},
    trait_defs::{
        cache::CacheLike,
        transaction::{TransactionLike, TxAccountInfoStage},
    },
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::TransactionParserFilter;

use super::bookside::{BookSide, BookSideIterItem};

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
        _decoded_transaction: &impl TransactionLike,
        _schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        return Err(anyhow!("forcing error"));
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
        )?;
        self.process_nodes(
            asks_tree,
            market,
            g_asks_side_orders,
            open_order_acc,
            &mut user_asks,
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
    ) -> Result<()> {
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
