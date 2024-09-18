use crate::{TransactionParserFilter, TransactionParserTrait};
use async_trait::async_trait;
use bytemuck::{Pod, Zeroable};
use itertools::Itertools;
use rust_decimal::prelude::ToPrimitive;
use solana_sdk::pubkey::Pubkey;
use std::sync::Arc;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{ClobFillSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{events::get_program_events_from_logs, step_utils::StepUtils},
};
use tokio::sync::Mutex;

//https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/logs.rs#L174
const FILL_LOG_DISCRIMINANT: [u8; 8] = [58, 230, 242, 3, 75, 113, 4, 169];
//https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/state/constants.rs#22
pub const MARKET_FIXED_DISCRIMINANT: u64 = 4859840929024028656;

//https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/logs.rs#L67
#[repr(C)]
#[derive(Clone, Copy, Zeroable, Pod)]
pub struct FillLog {
    pub market: Pubkey,
    pub maker: Pubkey,
    pub taker: Pubkey,
    //https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/quantities.rs#L210
    pub price: [u64; 2],
    //https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/quantities.rs#L193
    pub base_atoms: u64,
    //https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/quantities.rs#L184
    pub quote_atoms: u64,
    pub taker_is_buy: u8,
    pub _padding: [u8; 15],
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
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc_client: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        //can only fill if ix disc is 4 (swap) or 6 (batch update)
        //https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/program/instruction.rs#L8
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
        let logs = get_program_events_from_logs(txn.get_logs(), MANIFEST_PROGRAM);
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
        if fills.is_empty() {
            return Ok(());
        }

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
            //https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/state/market.rs#L70
            let base_mint_decimals = market_data[9];
            let quote_mint_decimals = market_data[10];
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
                //price is atoms to atoms so need to move decimal appropriately
                //this might be backwards
                let price = u64_slice_to_u128(fill.price)
                    .to_f64()
                    .ok_or(anyhow::anyhow!("Could not convert price to f64"))?;
                let dec_diff = quote_mint_decimals as i16 - base_mint_decimals as i16;
                let price = if dec_diff > 0 {
                    price / 10u64.pow(dec_diff as u32) as f64
                } else {
                    price * 10u64.pow(dec_diff.unsigned_abs() as u32) as f64
                };

                schema.push(Schema::ClobFill(ClobFillSchema {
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
                    base_qty: fill.base_atoms as f64 / 10u64.pow(base_mint_decimals as u32) as f64,
                    price,
                }));
            }
        }
        Ok(())
    }
}

//https://github.com/CKS-Systems/manifest/blob/1db2131f2d45f3177c067a171d110a0fb364a506/programs/manifest/src/quantities.rs#L224
#[inline]
fn u64_slice_to_u128(a: [u64; 2]) -> u128 {
    unsafe {
        let ptr: *const [u64; 2] = &a;
        *ptr.cast::<u128>()
    }
}
