use crate::{TransactionParserFilter, TransactionParserTrait};
use async_trait::async_trait;
use bytemuck::{Pod, Zeroable};
use itertools::Itertools;
use num_enum::{IntoPrimitive, TryFromPrimitive};
use rust_decimal::Decimal;
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use step_ingestooor_sdk::dooot::ClobUserDooot;
use step_ingestooor_sdk::{
    dooot::{ClobFillEventDooot, Dooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};
//https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/logs.rs#L174
const FILL_LOG_DISCRIMINANT: [u8; 8] = [58, 230, 242, 3, 75, 113, 4, 169];
const PLACE_ORDER_LOG_DISCRIMINANT: [u8; 8] = [157, 118, 247, 213, 47, 19, 164, 120];
const PLACE_ORDER_LOG_V2_DISCRIMINANT: [u8; 8] = [189, 97, 159, 235, 136, 5, 1, 141];

//https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/state/constants.rs#22
pub const MARKET_FIXED_DISCRIMINANT: u64 = 4859840929024028656;

//https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/logs.rs#L67
#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, Debug)]
pub struct FillLog {
    pub market: Pubkey,
    pub maker: Pubkey,
    pub taker: Pubkey,
    //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/logs.rs#L72
    pub base_mint: Pubkey,
    pub quote_mint: Pubkey,
    //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/quantities.rs#L210
    pub price: [u64; 2],
    //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/quantities.rs#L193
    pub base_atoms: u64,
    //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/quantities.rs#L184
    pub quote_atoms: u64,
    pub maker_sequence_number: u64,
    pub taker_sequence_number: u64,
    //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/logs.rs#L79
    pub taker_is_buy: u8,
    pub is_maker_global: u8,
    pub _padding: [u8; 14],
}
// https://github.com/CKS-Systems/manifest/blob/f42c5e8393cf41d3e1ed47d67ea0fb120fa4b108/lib/src/utils.rs#L25
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(transparent)]
pub struct PodBool(pub u8);
impl PodBool {
    pub const fn from_bool(b: bool) -> Self {
        Self(if b { 1 } else { 0 })
    }
}
impl From<bool> for PodBool {
    fn from(b: bool) -> Self {
        Self::from_bool(b)
    }
}
// https://github.com/CKS-Systems/manifest/blob/f42c5e8393cf41d3e1ed47d67ea0fb120fa4b108/programs/manifest/src/state/resting_order.rs#L29
unsafe impl bytemuck::Zeroable for OrderType {}
unsafe impl Pod for OrderType {}
#[derive(Debug, PartialEq, Clone, Copy, IntoPrimitive, TryFromPrimitive, Default)]
#[repr(u8)]
pub enum OrderType {
    // Normal limit order.
    #[default]
    Limit = 0,
    // Does not rest. Take only.
    ImmediateOrCancel = 1,
    // Fails if would cross the orderbook.
    PostOnly = 2,
    // Global orders are post only but use funds from the global account.
    Global = 3,
    // Reverse orders behave like an AMM. When filled, they place an order on
    // the other side of the book with a small fee (spread).
    Reverse = 4,
}
// https://github.com/CKS-Systems/manifest/blob/f42c5e8393cf41d3e1ed47d67ea0fb120fa4b108/programs/manifest/src/logs.rs#L92
#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, Debug)]
pub struct PlaceOrderLog {
    pub market: Pubkey,
    pub trader: Pubkey,
    pub price: QuoteAtomsPerBaseAtom,
    pub base_atoms: BaseAtoms,
    pub order_sequence_number: u64,
    pub order_index: u32,
    pub last_valid_slot: u32,
    pub order_type: OrderType,
    pub is_bid: PodBool,
    pub _padding: [u8; 6],
}
// https://github.com/CKS-Systems/manifest/blob/main/programs/manifest/src/quantities.rs#L229
#[derive(Clone, Copy, Default, Zeroable, Pod, Debug)]
#[repr(C)]
pub struct QuoteAtomsPerBaseAtom {
    pub(crate) inner: [u64; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, Debug)]
pub struct PlaceOrderLogV2 {
    pub market: Pubkey,
    pub trader: Pubkey,
    pub payer: Pubkey,
    pub price: QuoteAtomsPerBaseAtom,
    pub base_atoms: BaseAtoms,
    pub order_sequence_number: u64,
    pub order_index: u32,
    pub last_valid_slot: u32,
    pub order_type: OrderType,
    pub is_bid: PodBool,
    pub _padding: [u8; 6],
}
// https://github.com/CKS-Systems/manifest/blob/f42c5e8393cf41d3e1ed47d67ea0fb120fa4b108/programs/manifest/src/quantities.rs#L526
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
#[repr(transparent)]
pub struct BaseAtoms {
    inner: u64,
}
// https://github.com/CKS-Systems/manifest/blob/f42c5e8393cf41d3e1ed47d67ea0fb120fa4b108/programs/manifest/src/quantities.rs#L547
#[derive(Debug, Clone, Copy, Zeroable, Pod)]
#[repr(transparent)]
pub struct QuoteAtoms {
    inner: u64,
}
const CANCEL_ORDER_LOG_DISCRIMINANT: [u8; 8] = [22, 65, 71, 33, 244, 235, 255, 215];

#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod, Debug)]
pub struct CancelOrderLog {
    pub market: Pubkey,
    pub trader: Pubkey,
    pub order_sequence_number: u64,
}
const MANIFEST_PROGRAM: &str = "MNFSTqtC93rEfYHB6hF82sKdZpUDFWkViLByLd1k1Ms";
pub struct Manifest;

#[async_trait]
impl TransactionParserTrait for Manifest {
    fn get_name(&self) -> &'static str {
        "Manifest"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            MANIFEST_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<step_ingestooor_sdk::dooot::Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        //can only fill if ix disc is 4 (swap) or 6 (batch update)
        //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/program/instruction.rs#L8
        let any_ixs_that_fill = txn
            .get_non_parsed_program_ixs(&[MANIFEST_PROGRAM.into()])
            .any(|a| {
                if let Ok(data) = bs58::decode(&a.data).into_vec() {
                    data[0] == 4 || data[0] == 6
                } else {
                    log::error!("Could not decode ix data for manifest");
                    false
                }
            });

        if !any_ixs_that_fill {
            return Ok(());
        }

        //there was a batch update or swap
        //get all the logs
        let logs = txn.get_program_events_from_logs(MANIFEST_PROGRAM);
        //grab fills from the logs
        let fills = logs
            .iter()
            .filter_map(|log| {
                if log.len() < 8 {
                    None
                } else if log[0..8] == FILL_LOG_DISCRIMINANT {
                    let fill_log = bytemuck::try_from_bytes::<FillLog>(&log[8..]);
                    Some(fill_log)
                } else {
                    None
                }
            })
            .collect::<Result<Vec<&FillLog>, _>>()
            .map_err(|e| anyhow::anyhow!("Could not parse fill log: {}", e))?;

        let placed_orders = logs
            .iter()
            .filter_map(|log| {
                if log.len() < 8 {
                    None
                } else if log[..8] == PLACE_ORDER_LOG_DISCRIMINANT {
                    let placed_order = bytemuck::try_from_bytes::<PlaceOrderLog>(&log[8..]);
                    Some(placed_order)
                } else {
                    None
                }
            })
            .collect::<Result<Vec<&PlaceOrderLog>, _>>()
            .map_err(|e| anyhow::anyhow!("Could not parse place order log: {}", e))?;

        let placed_orders_v2 = logs
            .iter()
            .filter_map(|log| {
                if log.len() < 8 {
                    None
                } else if log[..8] == PLACE_ORDER_LOG_V2_DISCRIMINANT {
                    let placed_order = bytemuck::try_from_bytes::<PlaceOrderLogV2>(&log[8..]);
                    Some(placed_order)
                } else {
                    None
                }
            })
            .collect::<Result<Vec<&PlaceOrderLogV2>, _>>()
            .map_err(|e| anyhow::anyhow!("Could not parse place order log v2: {}", e))?;

        let cancelled_orders = logs
            .iter()
            .filter_map(|log| {
                if log.len() < 8 {
                    None
                } else if log[0..8] == CANCEL_ORDER_LOG_DISCRIMINANT {
                    let cancel_log = bytemuck::try_from_bytes::<CancelOrderLog>(&log[8..]);
                    Some(cancel_log)
                } else {
                    None
                }
            })
            .collect::<Result<Vec<&CancelOrderLog>, _>>()
            .map_err(|e| anyhow::anyhow!("Could not parse cancelled order log: {}", e))?;

        if fills.is_empty()
            && placed_orders.is_empty()
            && placed_orders_v2.is_empty()
            && cancelled_orders.is_empty()
        {
            return Ok(());
        }

        // Track filled order information for correlation with cancelled orders
        // Map of order_id -> (market_pubkey, filled_qty)
        let mut filled_orders: HashMap<String, (String, u64)> = HashMap::new();

        for (market_pubkey, fills) in fills
            .into_iter()
            .into_group_map_by(|a| a.market.to_string())
        {
            //decompress and decode the market data
            let market_data: Vec<u8> =
                txn.get_account_data_after(&market_pubkey)?
                    .ok_or(anyhow::anyhow!(
                        "Market {} for fill has empty post data",
                        market_pubkey
                    ))?;

            //yoink the fields we need from the market data
            //https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/state/market.rs#L70

            let base_mint_pubkey = Pubkey::new_from_array(
                market_data[16..48]
                    .try_into()
                    //not possible, but maintaining good form (no unwraps)
                    .map_err(|_| anyhow::anyhow!("base mint not a pubkey"))?,
            )
            .to_string();
            let quote_mint_pubkey = Pubkey::new_from_array(
                market_data[48..80]
                    .try_into()
                    //not possible, but maintaining good form (no unwraps)
                    .map_err(|_| anyhow::anyhow!("quote mint not a pubkey"))?,
            )
            .to_string();

            for fill in fills {
                let price = Decimal::from(u64_slice_to_u128(fill.price));

                // Track filled orders for both maker and taker
                let maker_order_id = fill.maker_sequence_number.to_string();
                let taker_order_id = fill.taker_sequence_number.to_string();

                // Update maker order fills
                filled_orders
                    .entry(maker_order_id)
                    .and_modify(|(_, qty)| *qty += fill.base_atoms)
                    .or_insert((market_pubkey.clone(), fill.base_atoms));

                // Update taker order fills
                filled_orders
                    .entry(taker_order_id)
                    .and_modify(|(_, qty)| *qty += fill.base_atoms)
                    .or_insert((market_pubkey.clone(), fill.base_atoms));

                dooot.push(Dooot::ClobFillEvent(ClobFillEventDooot {
                    time: txn.get_block_time(),
                    market_pubkey: market_pubkey.clone(),
                    base_mint_pubkey: base_mint_pubkey.clone(),
                    quote_mint_pubkey: quote_mint_pubkey.clone(),
                    maker_pubkey: fill.maker.to_string(),
                    taker_pubkey: fill.taker.to_string(),
                    referral_fee: 0.0,
                    maker_fee: 0.0,
                    taker_fee: 0.0,
                    program_id: MANIFEST_PROGRAM.to_string(),
                    buy_side: fill.taker_is_buy == 1,
                    referrer_pubkey: None,
                    base_qty: fill.base_atoms,
                    price,
                }));
            }
            for placed_order in &placed_orders {
                let clob_dooot = ClobUserDooot {
                    time: txn.get_block_time(),
                    program: MANIFEST_PROGRAM.to_string(),
                    market: market_pubkey.clone(),
                    account: "".to_string(), // they don't have a specific order acc so left as empty string
                    owner: placed_order.trader.to_string(),
                    order_id: placed_order.order_sequence_number.to_string(),
                    is_buy: placed_order.is_bid.0 != 0,
                    price: Decimal::from(placed_order.price.inner[0]),
                    unfilled_qty: placed_order.base_atoms.inner,
                    base_mint: base_mint_pubkey.clone(),
                    quote_mint: quote_mint_pubkey.clone(),
                    expiry_ts: None,
                    closed: false,
                };
                dooot.push(Dooot::ClobUser(clob_dooot));
            }
            for placed_order in &placed_orders_v2 {
                let clob_dooot = ClobUserDooot {
                    time: txn.get_block_time(),
                    program: MANIFEST_PROGRAM.to_string(),
                    market: market_pubkey.clone(),
                    account: "".to_string(), // they don't have a specific order acc so left as empty string
                    owner: placed_order.trader.to_string(),
                    order_id: placed_order.order_sequence_number.to_string(),
                    is_buy: placed_order.is_bid.0 != 0,
                    price: Decimal::from(placed_order.price.inner[0]),
                    unfilled_qty: placed_order.base_atoms.inner,
                    base_mint: base_mint_pubkey.clone(),
                    quote_mint: quote_mint_pubkey.clone(),
                    expiry_ts: None,
                    closed: false,
                };
                dooot.push(Dooot::ClobUser(clob_dooot));
            }
        }
        // Group cancelled orders by market to process them separately from fills
        let cancelled_orders_by_market = cancelled_orders
            .iter()
            .group_by(|order| order.market.to_string());
        for (market_pubkey, orders_iter) in cancelled_orders_by_market.into_iter() {
            // Convert the iterator to a Vec for easier handling
            let orders_for_market: Vec<&&CancelOrderLog> = orders_iter.collect();
            if orders_for_market.is_empty() {
                continue;
            }

            // Get market data to extract mint info
            let market_data: Vec<u8> = match txn.get_account_data_after(&market_pubkey)? {
                Some(data) => data,
                None => {
                    log::warn!(
                        "Market {} for cancelled order has empty post data",
                        market_pubkey
                    );
                    continue;
                }
            };

            // Extract base and quote mint from market data
            let base_mint_pubkey = Pubkey::new_from_array(
                market_data[16..48]
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("base mint not a pubkey"))?,
            )
            .to_string();

            let quote_mint_pubkey = Pubkey::new_from_array(
                market_data[48..80]
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("quote mint not a pubkey"))?,
            )
            .to_string();

            // Process each cancelled order
            for &&order in &orders_for_market {
                // Get order ID
                let order_id = order.order_sequence_number.to_string();

                // Check if this order was partially filled before cancellation
                let (filled_qty, partially_filled) = match filled_orders.get(&order_id) {
                    Some((_, qty)) => (*qty, true),
                    None => (0, false),
                };

                // Add a debug log to show correlation
                if partially_filled {
                    log::debug!(
                        "Order {} was partially filled with {} base atoms before cancellation",
                        &order_id,
                        filled_qty
                    );
                }

                // Create a more informative ClobUserDooot with fill information
                let clob_dooot = ClobUserDooot {
                    time: txn.get_block_time(),
                    program: MANIFEST_PROGRAM.to_string(),
                    market: market_pubkey.clone(),
                    account: "".to_string(), // they don't have a specific order acc so left as empty string
                    owner: order.trader.to_string(),
                    order_id,
                    // For cancelled orders where we don't know if it was buy/sell, check filled_orders
                    // Default to false if we don't know
                    is_buy: false,
                    price: Decimal::ZERO, // We don't have price info in cancel logs
                    // Use the filled quantity from our tracking
                    unfilled_qty: filled_qty,
                    base_mint: base_mint_pubkey.clone(),
                    quote_mint: quote_mint_pubkey.clone(),
                    expiry_ts: None,
                    // If the order was partially filled, it's not completely closed
                    // Only fully unfilled orders that were cancelled are truly closed
                    closed: !partially_filled,
                };
                dooot.push(Dooot::ClobUser(clob_dooot));
            }
        }
        Ok(())
    }
}

//https://github.com/CKS-Systems/manifest/blob/918d0aa3da6df95f300be987986b3f4542138417/programs/manifest/src/quantities.rs#L224
#[inline]
fn u64_slice_to_u128(a: [u64; 2]) -> u128 {
    unsafe {
        let ptr: *const [u64; 2] = &a;
        *ptr.cast::<u128>()
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use step_ingestooor_sdk::structs::simple_mem_cache::SimpleMemCache;

    use super::*;
    use serde_json::Value;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;

    #[tokio::test]
    async fn market_info() {
        let cache = SimpleMemCache::new(None).await;

        let message_json = fs::read_to_string("./tests/manifest/market_info.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooots = vec![];
        let parser = Manifest;
        parser
            .invoke(&decoded_txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooots.len(), 8);
    }
    #[tokio::test]
    async fn same_decimals() {
        let cache = SimpleMemCache::new(None).await;

        let message_json = fs::read_to_string("./tests/manifest/same-decimals.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooots = vec![];
        let parser = Manifest;
        parser
            .invoke(&decoded_txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        assert_eq!(dooots.len(), 2);
        let dooot = dooots.first().unwrap();
        match dooot {
            Dooot::ClobFillEvent(fill) => {
                assert_eq!(
                    fill.program_id,
                    "MNFSTqtC93rEfYHB6hF82sKdZpUDFWkViLByLd1k1Ms"
                );
                assert_eq!(
                    fill.market_pubkey,
                    "FbvzQZheEPt7ppvLUxMYcyqqsyaFccLawpEk1NstidvS"
                );
                assert_eq!(
                    fill.base_mint_pubkey,
                    "6cvrZWgEUkr82yKAmxp5cQu7wgYYBPULf16EUBp4pump"
                );
                assert_eq!(
                    fill.quote_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(
                    fill.taker_pubkey,
                    "DanayVvgHg3dFjhJgjNECxU589vGjzmwRBBZ7nCMVzUg"
                );
                assert_eq!(
                    fill.maker_pubkey,
                    "CDY3cxDRUrcJp8DNhPS8X6CR3FGDjrErYv1PcgsEeNMV"
                );
                assert!(fill.buy_side);
                assert_eq!(fill.base_qty, 3000000);
                assert_eq!(fill.price, Decimal::from(10248081000000000u128));
                assert_eq!(fill.taker_fee, 0.0);
                assert_eq!(fill.maker_fee, 0.0);
                assert_eq!(fill.referrer_pubkey, None);
                assert_eq!(fill.referral_fee, 0.0);
            }
            _ => panic!("wrong dooot type"),
        }
    }

    #[tokio::test]
    async fn diff_decimals() {
        let cache = SimpleMemCache::new(None).await;

        let message_json = fs::read_to_string("./tests/manifest/diff-decimals.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooots = vec![];
        let parser = Manifest;
        parser
            .invoke(&decoded_txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        assert_eq!(dooots.len(), 2);
        let dooot = dooots.first().unwrap();
        match dooot {
            Dooot::ClobFillEvent(fill) => {
                assert_eq!(
                    fill.program_id,
                    "MNFSTqtC93rEfYHB6hF82sKdZpUDFWkViLByLd1k1Ms"
                );
                assert_eq!(
                    fill.market_pubkey,
                    "ENhU8LsaR7vDD2G1CsWcsuSGNrih9Cv5WZEk7q9kPapQ"
                );
                assert_eq!(
                    fill.base_mint_pubkey,
                    "So11111111111111111111111111111111111111112"
                );
                assert_eq!(
                    fill.quote_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(
                    fill.taker_pubkey,
                    "DanayVvgHg3dFjhJgjNECxU589vGjzmwRBBZ7nCMVzUg"
                );
                assert_eq!(
                    fill.maker_pubkey,
                    "CVxGkSTTkmKCf1RvSw1S72HYe6P8SnWrdiSufoT65gBz"
                );
                assert!(fill.buy_side);
                assert_eq!(fill.base_qty, 4472347);
                assert_eq!(fill.price, Decimal::from(223596220000000000u128));
                assert_eq!(fill.taker_fee, 0.0);
                assert_eq!(fill.maker_fee, 0.0);
                assert_eq!(fill.referrer_pubkey, None);
                assert_eq!(fill.referral_fee, 0.0);
            }
            _ => panic!("wrong dooot type"),
        }
    }
}
