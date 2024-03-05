use std::collections::HashSet;

use anyhow::Result;
use async_trait::async_trait;
use borsh::BorshDeserialize;

use log::{debug, error, info};
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use step_ingestooor_sdk::{
    cache::CacheInstance,
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema},
    transaction::TransactionLike,
    utils::util_fns::unpack_mint_any_size,
};

#[derive(BorshDeserialize)]
struct RaydiumAmmPoolV4 {
    pub status: u64,
    pub _nonce: u64,
    pub _order_num: u64,
    pub _depth: u64,
    pub coin_decimals: u64,
    pub pc_decimals: u64,
    pub _state: u64,
    pub _reset_flag: u64,
    pub _min_size: u64,
    pub _vol_max_cut_ratio: u64,
    pub _amount_wave_ratio: u64,
    pub _coin_lot_size: u64,
    pub _pc_lot_size: u64,
    pub _min_price_multiplier: u64,
    pub _max_price_multiplier: u64,
    pub system_decimals_value: u64,
    // Fees
    pub _min_separate_numerator: u64,
    pub _min_separate_denominator: u64,
    pub _trade_fee_numerator: u64,
    pub _trade_fee_denominator: u64,
    pub _pnl_numerator: u64,
    pub _pnl_denominator: u64,
    pub _swap_fee_numerator: u64,
    pub _swap_fee_denominator: u64,
    // OutPutData
    pub need_take_pnl_coin: u64,
    pub need_take_pnl_pc: u64,
    pub _total_pnl_pc: u64,
    pub _total_pnl_coin: u64,
    pub _pool_total_deposit_pc: u128,
    pub _pool_total_deposit_coin: u128,
    pub _swap_coin_in_amount: u128,
    pub _swap_pc_out_amount: u128,
    pub _swap_coin2_pc_fee: u64,
    pub _swap_pc_in_amount: u128,
    pub _swap_coin_out_amount: u128,
    pub _swap_pc2_coin_fee: u64,
    // Accounts
    pub pool_coin_token_account: Pubkey,
    pub pool_pc_token_account: Pubkey,
    pub coin_mint_address: Pubkey,
    pub pc_mint_address: Pubkey,
    pub lp_mint_address: Pubkey,
    pub amm_open_orders: Pubkey,
    pub serum_market: Pubkey,
    pub serum_program_id: Pubkey,
    pub _amm_target_orders: Pubkey,
    pub _pool_withdraw_queue: Pubkey,
    pub _pool_temp_lp_token_account: Pubkey,
    pub _amm_owner: Pubkey,
    pub _pnl_owner: Pubkey,
}
enum LiquidityPoolStatus {
    Uninitialized,
    _Initialized,
    Disabled,
    _RemoveLiquidityOnly,
    _LiquidityOnly,
    _OrderBook,
    _Swap,
    _WaitingForStart,
}
pub struct RaydiumAmmV4;

const RAYDIUM_AMM_V4_PROGRAM: &str = "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8";

#[async_trait]
impl crate::TransactionParserTrait for RaydiumAmmV4 {
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::AccountId(
            RAYDIUM_AMM_V4_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: CacheInstance,
        _connection: RpcInstance,
    ) -> Result<()> {
        let accts = decoded_transaction.get_account_keys();
        let ixs = decoded_transaction.get_flattened_ixs();
        //pool accounts are the 2nd account in any ray v4 instruction
        let pool_pubkeys = ixs
            .filter_map(|a| {
                match a.instruction {
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(_)) => {
                        None //raydium txs aren't parsed
                    }
                    UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(partial_dec)) => {
                        if partial_dec.program_id == RAYDIUM_AMM_V4_PROGRAM {
                            Some(&partial_dec.accounts[1])
                        } else {
                            None
                        }
                    }
                    UiInstruction::Compiled(comp) => {
                        if accts[comp.program_id_index as usize].pubkey == RAYDIUM_AMM_V4_PROGRAM {
                            Some(&accts[comp.accounts[1] as usize].pubkey)
                        } else {
                            None
                        }
                    }
                }
            })
            .collect::<HashSet<_>>();
        for pool_pubkey in pool_pubkeys {
            let pool = decoded_transaction
                .get_account_data_after(pool_pubkey.as_str())?
                .map(|data| RaydiumAmmPoolV4::try_from_slice(&data));
            match pool {
                None => {
                    error!("Failed to find Raydium AMM V4 pool data for {pool_pubkey}");
                }
                Some(Err(e)) => {
                    error!("Failed to decode Raydium AMM V4 pool data for {pool_pubkey}: {e}");
                }
                Some(Ok(pool)) => {
                    let u = self.get_underlying_info(&pool, cache.clone(), decoded_transaction);
                    if let Ok(Some(u)) = u {
                        schema.push(Schema::MintUnderlyings(u));
                    } else if let Err(e) = u {
                        error!("Failed to get underlying info for Raydium AMM V4 pool {pool_pubkey}: {e}");
                    }
                }
            }
        }
        Ok(())
    }
}

impl RaydiumAmmV4 {
    fn get_underlying_info(
        &self,
        pool: &RaydiumAmmPoolV4,
        _cache: CacheInstance,
        decoded_transaction: &impl TransactionLike,
    ) -> Result<Option<MintUnderlyingSchema>> {
        //some invalid state checks
        if pool.status == LiquidityPoolStatus::Disabled as u64 {
            return Ok(None);
        };
        if pool.status == LiquidityPoolStatus::Uninitialized as u64 {
            return Ok(None);
        };
        if pool.lp_mint_address == Pubkey::default() {
            return Ok(None);
        };
        if pool.pc_mint_address == pool.serum_market {
            return Ok(None);
        };

        //get the amount of token in the pool
        let pool_base_token_total = match decoded_transaction
            .get_post_token_account_balance(pool.pool_coin_token_account.to_string().as_str())
        {
            Ok(Some(b)) => b,
            Ok(None) => {
                error!(
                    "Failed to find pool coin token account for Raydium AMM V4 pool {}",
                    pool.pool_coin_token_account
                );
                return Ok(None);
            }
            Err(e) => {
                error!(
                    "Failed to get pool coin token account balance for Raydium AMM V4 pool {}: {e}",
                    pool.pool_coin_token_account
                );
                return Ok(None);
            }
        };
        let pool_quote_token_total = match decoded_transaction
            .get_post_token_account_balance(pool.pool_pc_token_account.to_string().as_str())
        {
            Ok(Some(b)) => b,
            Ok(None) => {
                error!(
                    "Failed to find pool pc token account for Raydium AMM V4 pool {}",
                    pool.pool_pc_token_account
                );
                return Ok(None);
            }
            Err(e) => {
                error!(
                    "Failed to get pool pc token account balance for Raydium AMM V4 pool {}: {e}",
                    pool.pool_pc_token_account
                );
                return Ok(None);
            }
        };

        //get the amount of token in open orders
        let open_orders_bytes =
            decoded_transaction.get_account_data_after(pool.amm_open_orders.to_string().as_str());
        if open_orders_bytes.is_err() {
            error!(
                "Failed to decode open orders account for Raydium AMM V4 pool {}",
                pool.amm_open_orders
            );
            return Ok(None);
        }
        let open_orders_bytes = open_orders_bytes.unwrap();
        if open_orders_bytes.is_none() {
            error!(
                "Failed to find open orders account for Raydium AMM V4 pool {}",
                pool.amm_open_orders
            );
            return Ok(None);
        }
        let open_orders_bytes = open_orders_bytes.unwrap();

        //serum v1 program has 1 less header byte than v2, v3, and ob
        let header_byte_count = if pool.serum_program_id.to_string()
            == "4ckmDgGdxQoPDLUkDT3vHgSAkzA3QRdNq5ywwY4sUSJn"
        {
            5
        } else {
            6
        };
        let oo_base_token_total = u64::from_le_bytes(
            open_orders_bytes[header_byte_count + 80..header_byte_count + 88]
                .try_into()
                .unwrap(),
        );
        let oo_quote_token_total = u64::from_le_bytes(
            open_orders_bytes[header_byte_count + 96..header_byte_count + 104]
                .try_into()
                .unwrap(),
        );

        let mut quote_token_total = pool_quote_token_total + oo_quote_token_total;
        let mut base_token_total = pool_base_token_total + oo_base_token_total;
        if quote_token_total == 0 || base_token_total == 0 {
            info!(
                "Raydium AMM V4 pool {} has 0 base or quote token total",
                pool.amm_open_orders
            );
            return Ok(None);
        }

        //subtract out the pnl
        base_token_total -= pool.need_take_pnl_coin;
        quote_token_total -= pool.need_take_pnl_pc;

        let lp_mint = match decoded_transaction
            .get_account_data_after(pool.lp_mint_address.to_string().as_str())
        {
            Ok(Some(data)) => {
                let res = unpack_mint_any_size(data.as_slice());
                if res.is_err() {
                    error!(
                        "Failed to decode LP mint account for Raydium AMM V4 pool {}: {}",
                        pool.lp_mint_address,
                        res.err().unwrap()
                    );
                    return Ok(None);
                }
                res.unwrap()
            }
            Ok(None) => {
                error!(
                    "Failed to find LP mint account for Raydium AMM V4 pool {}",
                    pool.lp_mint_address
                );
                return Ok(None);
            }
            Err(e) => {
                error!(
                    "Failed to get LP mint account balance for Raydium AMM V4 pool {}: {e}",
                    pool.lp_mint_address
                );
                return Ok(None);
            }
        };
        debug!("system decimals value is {}", pool.system_decimals_value);

        let lp_token_supply = lp_mint.supply as f64 / 10u64.pow(lp_mint.decimals as u32) as f64;
        let base_token_total =
            base_token_total as f64 / 10u64.pow(pool.coin_decimals as u32) as f64;
        let quote_token_total =
            quote_token_total as f64 / 10u64.pow(pool.pc_decimals as u32) as f64;

        let mints = vec![
            pool.coin_mint_address.to_string(),
            pool.pc_mint_address.to_string(),
        ];
        let mints_qty_per_one_parent = vec![
            base_token_total / lp_token_supply,
            quote_token_total / lp_token_supply,
        ];

        Ok(Some(MintUnderlyingSchema {
            time: decoded_transaction.get_blocktime_as_naive_datetime()?,
            mint_pubkey: pool.lp_mint_address.to_string(),
            platform_program_pubkey: RAYDIUM_AMM_V4_PROGRAM.to_string(),
            mints,
            mints_qty_per_one_parent,
        }))
    }
}
