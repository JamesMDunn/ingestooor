use core::f64;
use std::{collections::HashMap, slice::Iter, sync::Arc};

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use borsh::BorshDeserialize;
use chrono::NaiveDateTime;
use log::debug;
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_idl_gens::openbook_v2_gen::{
    AnyNode, BookSide, EventUnion, InstructionUnion, Market,
};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{ClobFillSchema, OpenOrderUStateSchema, OrderBookGStateSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{events::get_program_events_from_logs, util_fns::get_partially_decoded_variant},
};
use tokio::sync::Mutex;

use crate::TransactionParserFilter;

pub const OPENBOOK_V2_PROGRAM: &str = "opnb2LAfJYbRMAHHvqjCwQxanZn7ReEHp1k81EohpZb";

pub struct OpenbookV2;

#[derive(Debug, BorshDeserialize)]
pub struct LeafNode {
    /// NodeTag TODO could run checks to match this
    // pub tag: u8,

    /// Index into the owning OpenOrdersAccount's OpenOrders
    pub owner_slot: u8,

    /// Time in seconds after `timestamp` at which the order expires.
    /// A value of 0 means no expiry.
    pub time_in_force: u16,

    pub padding: [u8; 4],

    /// The binary tree key, see new_node_key()
    pub key: u128,

    /// Address of the owning OpenOrdersAccount
    pub owner: Pubkey,

    /// Number of base lots to buy or sell, always >=1
    pub quantity: i64,

    /// The time the order was placed
    pub timestamp: u64,

    /// If the effective price of an oracle pegged order exceeds this limit,
    /// it will be considered invalid and may be removed.
    ///
    /// Only applicable in the oracle_pegged OrderTree
    pub peg_limit: i64,

    /// User defined id for this order, used in FillEvents
    pub client_order_id: u64,
}

impl LeafNode {
    #[inline(always)]
    pub fn price_data(&self) -> u64 {
        (self.key >> 64) as u64
    }
}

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
        let events_union =
            get_program_events_from_logs(decoded_transaction.get_logs(), OPENBOOK_V2_PROGRAM)
                .iter()
                .filter_map(|e| EventUnion::try_from_slice(e).ok())
                .collect::<Vec<EventUnion>>();
        debug!(
            "OPENBOOK V2 PARSER {:?} ",
            decoded_transaction.get_post_datums()
        );

        for event in &events_union {
            match event {
                // FillLog emitted on consumeEvents instruction or placeTakeOrder
                EventUnion::FillLog(fill) => {
                    let market_pubkey = fill.market.to_string();
                    println!("market pubkey {:?}", market_pubkey);
                    let market_data = decoded_transaction
                        .get_account_data_after(&market_pubkey)?
                        .ok_or_else(|| anyhow!("Market data not found: {}", &market_pubkey))?;
                    let market = Market::try_from_slice(&market_data[8..])
                        .map_err(|e| anyhow!("Failed to parse market: {}", e))?;

                    println!("base_decimals {:?}", market.base_decimals);

                    let base_qty = fill.quantity as f64 / 100.0;
                    let price = fill.price as f64 / 10000.0; //todo is this correct for all?

                    let buy_side = fill.taker_side == 1;

                    let clob = ClobFillSchema {
                        price,
                        base_qty,
                        maker_fee: 0.0,
                        referral_fee: 1.0,
                        taker_fee: 1.0,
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
                }
                _ => continue,
            }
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

            match ix_decoded {
                InstructionUnion::PlaceTakeOrder(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let market_pubkey = &part_dec.accounts[2];
                    let bids_pubkey = &part_dec.accounts[4];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in PlaceTakeOrder: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();
                    let asks_pubkey = &part_dec.accounts[5];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in PlaceTakeOrder: {}", &asks_pubkey)
                        })?;

                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        None,
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        None,
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                }
                InstructionUnion::PlaceOrder(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[4];
                    let bids_pubkey = &part_dec.accounts[5];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in PlaceTakeOrder: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[6];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in PlaceTakeOrder: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::PlaceOrders(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[5];
                    let bids_pubkey = &part_dec.accounts[6];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in PlaceOrders: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[7];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in PlaceOrders: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::CancelAllAndPlaceOrders(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[5];
                    let bids_pubkey = &part_dec.accounts[6];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!(
                                "Bids data not found in CancelAllAndPlaceOrders: {}",
                                &bids_pubkey
                            )
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[7];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!(
                                "Asks data not found in CancelAllAndPlaceOrders: {}",
                                &asks_pubkey
                            )
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::EditOrder(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[4];
                    let bids_pubkey = &part_dec.accounts[5];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in EditOrder: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[6];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in EditOrder: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::EditOrderPegged(ix) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[4];
                    let bids_pubkey = &part_dec.accounts[5];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in EditOrderPegged: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[6];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in EditOrderPegged: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::CancelOrder(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[2];
                    let bids_pubkey = &part_dec.accounts[3];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in CancelOrder: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[4];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in CancelOrder: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();

                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::CancelAllOrders(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[2];
                    let bids_pubkey = &part_dec.accounts[3];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in CancelAllOrders: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[4];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in CancelAllOrders: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();

                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
                InstructionUnion::CreateMarket(_) => {
                    // user_signer = part_dec.accounts[0];
                    // user_order_acc_pubkey = part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[0];
                    let bids_pubkey = &part_dec.accounts[2];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in CreateMarket: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[3];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in CreateMarket: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        None,
                        &market_pubkey,
                        None,
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        None,
                        &market_pubkey,
                        None,
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    // No user orders to submit
                }
                InstructionUnion::CancelOrderByClientOrderId(_) => {
                    let user_signer = &part_dec.accounts[0];
                    let user_order_acc_pubkey = &part_dec.accounts[1];
                    let market_pubkey = &part_dec.accounts[2];
                    let bids_pubkey = &part_dec.accounts[3];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!(
                                "Bids data not found in CancelOrderByClientOrderId: {}",
                                &bids_pubkey
                            )
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;
                    let bids_tree = bids.nodes.nodes.iter();

                    let asks_pubkey = &part_dec.accounts[4];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!(
                                "Asks data not found in CancelOrderByClientOrderId: {}",
                                &asks_pubkey
                            )
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_tree = asks.nodes.nodes.iter();
                    let mut bids_orders: Vec<f64> = vec![];
                    let mut asks_orders: Vec<f64> = vec![];

                    let user_bids = self.set_order_book_orders(
                        bids_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut bids_orders,
                        true,
                    )?;

                    let user_asks = self.set_order_book_orders(
                        asks_tree,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        Some(&user_order_acc_pubkey),
                        &market_pubkey,
                        Some(&user_signer),
                        &mut asks_orders,
                        false,
                    )?;

                    self.submit_global_book(
                        schema,
                        decoded_transaction.get_blocktime_as_naive_datetime()?,
                        market_pubkey.clone(),
                        bids_orders,
                        asks_orders,
                        &mut processed_cache,
                    )?;
                    if let Some(user_bids) = user_bids {
                        self.submit_user_order(schema, user_bids, &mut processed_cache)?;
                    }
                    if let Some(user_asks) = user_asks {
                        self.submit_user_order(schema, user_asks, &mut processed_cache)?;
                    }
                }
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
        }

        Ok(())
    }
}

impl OpenbookV2 {
    // set the global books bid or ask orders & the user's open orders.
    // This won't get all the user's open orders accounts. Only the open order acc passed in to the instruction.
    pub fn set_order_book_orders(
        &self,
        tree: Iter<AnyNode>,
        time: NaiveDateTime,
        open_order_acc: Option<&String>,
        market: &String,
        user_signer: Option<&String>,
        global_side_orders: &mut Vec<f64>,
        is_bid: bool,
    ) -> Result<Option<OpenOrderUStateSchema>> {
        let mut user_orders: Vec<f64> = vec![];
        for node in tree {
            let leaf = LeafNode::try_from_slice(&node.data)?;
            let quantity = leaf.quantity as f64;
            if quantity == 0.0 {
                continue;
            }
            // TODO check decimals on these
            let price_div = 10u64.pow(4) as f64;
            let quantity_div = 10u64.pow(2) as f64;
            // owner is the open orders account
            let open_order_leaf_acc = leaf.owner.to_string();
            println!("raw price {}", leaf.price_data());
            let price = leaf.price_data() as f64 / price_div;
            global_side_orders.push(price);
            global_side_orders.push(quantity / quantity_div);
            if open_order_acc == Some(&open_order_leaf_acc) {
                user_orders.push(price);
                user_orders.push(quantity / quantity_div);
            }
        }

        match (open_order_acc, user_signer) {
            (Some(open_order_acc), Some(user_signer)) => {
                let open_order = OpenOrderUStateSchema {
                    time,
                    owner: user_signer.to_string(),
                    account: open_order_acc.to_string(),
                    market: market.to_string(),
                    orders: user_orders,
                    is_bid,
                };
                return Ok(Some(open_order));
            }
            _ => {}
        }
        Ok(None)
    }

    pub fn submit_global_book(
        &self,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        time: NaiveDateTime,
        market: String,
        bids: Vec<f64>,
        asks: Vec<f64>,
        cache: &mut HashMap<String, bool>,
    ) -> Result<()> {
        if cache.contains_key(&market) {
            return Ok(());
        }
        cache.insert(market.clone(), true);
        schema.push(Schema::OrderBook(OrderBookGStateSchema {
            time,
            market,
            bids,
            asks,
        }));
        Ok(())
    }

    pub fn submit_user_order(
        &self,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        open_order: OpenOrderUStateSchema,
        cache: &mut HashMap<String, bool>,
    ) -> Result<()> {
        let side = if open_order.is_bid { "bid" } else { "ask" };
        let key = format!("{}-{}", open_order.account, side);
        if cache.contains_key(&key) {
            return Ok(());
        }
        cache.insert(key, true);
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

        let message_json = fs::read_to_string("./tests/openbook_v2/place_order2.json").unwrap();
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
