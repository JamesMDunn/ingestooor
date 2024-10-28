use std::{
    collections::HashMap,
    str::FromStr,
    sync::{mpsc::SyncSender, Arc},
};

use crate::staking::solend::decimal::Decimal;
use crate::staking::solend::LendingError;
use crate::staking::solend::RateLimiter;
use crate::staking::solend::RATE_LIMITER_LEN;
use crate::staking::solend::{unpack_bool, unpack_decimal};
use anyhow::{Context, Result};
use arrayref::array_ref;
use arrayref::array_refs;
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use rust_decimal::prelude::ToPrimitive;
use solana_sdk::msg;
use solana_sdk::sysvar::slot_history::ProgramError;
use solana_sdk::{program_pack::Pack, pubkey::PUBKEY_BYTES};
use std::cmp::{max, min};
use tokio::sync::Mutex;

use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
        step_utils::StepUtils,
        util_fns::{check_token_account_type, convert_blocktime_to_micros, TokenAccountType},
    },
};

use crate::{
    state_source::{AccountProvider, StateSource},
    TransactionParserFilter, TransactionParserTrait,
};

/// structure, impl functions and the other files that exist in solend has taken from this repo -> https://github.com/solendprotocol/solana-program-library/tree/mainnet/token-lending/sdk/src

pub struct Solend;
pub const SOLEND_PROTOCOL_ID: &str = "So1endDq2YkqhipRh3WViPa8hdiSpxWy6z3Z6tMCpAo";
pub const RESERVE_LEN: usize = 619;
pub const PROGRAM_VERSION: u8 = 1;
pub const MAX_PROTOCOL_LIQUIDATION_FEE_DECA_BPS: u8 = 100;

#[derive(Debug, Clone)]
pub struct Reserve {
    pub version: u8,
    pub last_update: LastUpdate,
    pub lending_market: Pubkey,
    pub liquidity: ReserveLiquidity,
    pub collateral: ReserveCollateral,
    pub config: ReserveConfig,
    pub rate_limiter: RateLimiter,
    pub attributed_borrow_value: Decimal,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct LastUpdate {
    pub slot: u64,
    pub stale: bool,
}

#[derive(BorshDeserialize, Debug, Default, Clone)]
pub struct ReserveLiquidity {
    pub mint_pubkey: Pubkey,
    pub mint_decimals: u8,
    pub supply_pubkey: Pubkey,
    pub pyth_oracle_pubkey: Pubkey,
    pub switchboard_oracle_pubkey: Pubkey,
    pub available_amount: u64,
    pub borrowed_amount_wads: Decimal,
    pub cumulative_borrow_rate_wads: Decimal,
    pub accumulated_protocol_fees_wads: Decimal,
    pub market_price: Decimal,
    pub smoothed_market_price: Decimal,
    pub extra_market_price: Option<Decimal>,
}

#[derive(BorshDeserialize, Debug, Default, Clone)]
pub struct ReserveCollateral {
    pub mint_pubkey: Pubkey,
    pub mint_total_supply: u64,
    pub supply_pubkey: Pubkey,
}

#[derive(BorshDeserialize, Debug, Default, Clone)]
pub struct ReserveConfig {
    pub optimal_utilization_rate: u8,
    pub max_utilization_rate: u8,
    pub loan_to_value_ratio: u8,
    pub liquidation_bonus: u8,
    pub max_liquidation_bonus: u8,
    pub liquidation_threshold: u8,
    pub max_liquidation_threshold: u8,
    pub min_borrow_rate: u8,
    pub optimal_borrow_rate: u8,
    pub max_borrow_rate: u8,
    pub super_max_borrow_rate: u64,
    pub fees: ReserveFees,
    pub deposit_limit: u64,
    pub borrow_limit: u64,
    pub fee_receiver: Pubkey,
    pub protocol_liquidation_fee: u8,
    pub protocol_take_rate: u8,
    pub added_borrow_weight_bps: u64,
    pub reserve_type: ReserveType,
    pub scaled_price_offset_bps: i64,
    pub extra_oracle_pubkey: Option<Pubkey>,
    pub attributed_borrow_limit_open: u64,
    pub attributed_borrow_limit_close: u64,
}

#[derive(BorshDeserialize, BorshSerialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReserveType {
    #[default]
    Regular = 0,
    Isolated = 1,
}
impl FromStr for ReserveType {
    type Err = ProgramError;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match input {
            "Regular" => Ok(ReserveType::Regular),
            "Isolated" => Ok(ReserveType::Isolated),
            _ => Err(LendingError::InvalidConfig.into()),
        }
    }
}

impl ReserveType {
    pub fn from_u8(value: u8) -> Result<Self, ProgramError> {
        match value {
            0 => Ok(ReserveType::Regular),
            1 => Ok(ReserveType::Isolated),
            _ => Err(LendingError::InvalidConfig.into()),
        }
    }
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReserveFees {
    pub borrow_fee_wad: u64,
    pub flash_loan_fee_wad: u64,
    pub host_fee_percentage: u8,
}

#[derive(BorshDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RateLimiterConfig {
    pub window_duration: u64,
    pub max_outflow: u64,
}

impl Reserve {
    #![allow(clippy::unwrap_used)]
    fn unpack_from_slice(input: &[u8]) -> Result<Self, ProgramError> {
        let input = array_ref![input, 0, RESERVE_LEN];
        #[allow(clippy::ptr_offset_with_cast)]
        let (
            version,
            last_update_slot,
            last_update_stale,
            lending_market,
            liquidity_mint_pubkey,
            liquidity_mint_decimals,
            liquidity_supply_pubkey,
            liquidity_pyth_oracle_pubkey,
            liquidity_switchboard_oracle_pubkey,
            liquidity_available_amount,
            liquidity_borrowed_amount_wads,
            liquidity_cumulative_borrow_rate_wads,
            liquidity_market_price,
            collateral_mint_pubkey,
            collateral_mint_total_supply,
            collateral_supply_pubkey,
            config_optimal_utilization_rate,
            config_loan_to_value_ratio,
            config_liquidation_bonus,
            config_liquidation_threshold,
            config_min_borrow_rate,
            config_optimal_borrow_rate,
            config_max_borrow_rate,
            config_fees_borrow_fee_wad,
            config_fees_flash_loan_fee_wad,
            config_fees_host_fee_percentage,
            config_deposit_limit,
            config_borrow_limit,
            config_fee_receiver,
            config_protocol_liquidation_fee,
            config_protocol_take_rate,
            liquidity_accumulated_protocol_fees_wads,
            rate_limiter,
            config_added_borrow_weight_bps,
            liquidity_smoothed_market_price,
            config_asset_type,
            config_max_utilization_rate,
            config_super_max_borrow_rate,
            config_max_liquidation_bonus,
            config_max_liquidation_threshold,
            config_scaled_price_offset_bps,
            config_extra_oracle_pubkey,
            liquidity_extra_market_price_flag,
            liquidity_extra_market_price,
            attributed_borrow_value,
            config_attributed_borrow_limit_open,
            config_attributed_borrow_limit_close,
            _padding,
        ) = array_refs![
            input,
            1,
            8,
            1,
            PUBKEY_BYTES,
            PUBKEY_BYTES,
            1,
            PUBKEY_BYTES,
            PUBKEY_BYTES,
            PUBKEY_BYTES,
            8,
            16,
            16,
            16,
            PUBKEY_BYTES,
            8,
            PUBKEY_BYTES,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
            8,
            8,
            1,
            8,
            8,
            PUBKEY_BYTES,
            1,
            1,
            16,
            RATE_LIMITER_LEN,
            8,
            16,
            1,
            1,
            8,
            1,
            1,
            8,
            32,
            1,
            16,
            16,
            8,
            8,
            49
        ];

        let version = u8::from_le_bytes(*version);
        if version > PROGRAM_VERSION {
            msg!("Reserve version does not match lending program version");
            return Err(ProgramError::InvalidAccountData);
        }

        let optimal_utilization_rate = u8::from_le_bytes(*config_optimal_utilization_rate);
        let max_borrow_rate = u8::from_le_bytes(*config_max_borrow_rate);

        // on program upgrade, the max_* values are zero, so we need to safely account for that.
        let liquidation_bonus = u8::from_le_bytes(*config_liquidation_bonus);
        let max_liquidation_bonus = max(
            liquidation_bonus,
            u8::from_le_bytes(*config_max_liquidation_bonus),
        );
        let liquidation_threshold = u8::from_le_bytes(*config_liquidation_threshold);
        let max_liquidation_threshold = max(
            liquidation_threshold,
            u8::from_le_bytes(*config_max_liquidation_threshold),
        );

        Ok(Self {
            version,
            last_update: LastUpdate {
                slot: u64::from_le_bytes(*last_update_slot),
                stale: unpack_bool(last_update_stale)?,
            },
            lending_market: Pubkey::new_from_array(*lending_market),
            liquidity: ReserveLiquidity {
                mint_pubkey: Pubkey::new_from_array(*liquidity_mint_pubkey),
                mint_decimals: u8::from_le_bytes(*liquidity_mint_decimals),
                supply_pubkey: Pubkey::new_from_array(*liquidity_supply_pubkey),
                pyth_oracle_pubkey: Pubkey::new_from_array(*liquidity_pyth_oracle_pubkey),
                switchboard_oracle_pubkey: Pubkey::new_from_array(
                    *liquidity_switchboard_oracle_pubkey,
                ),
                available_amount: u64::from_le_bytes(*liquidity_available_amount),
                borrowed_amount_wads: unpack_decimal(liquidity_borrowed_amount_wads),
                cumulative_borrow_rate_wads: unpack_decimal(liquidity_cumulative_borrow_rate_wads),
                accumulated_protocol_fees_wads: unpack_decimal(
                    liquidity_accumulated_protocol_fees_wads,
                ),
                market_price: unpack_decimal(liquidity_market_price),
                smoothed_market_price: unpack_decimal(liquidity_smoothed_market_price),
                extra_market_price: match liquidity_extra_market_price_flag[0] {
                    0 => None,
                    1 => Some(unpack_decimal(liquidity_extra_market_price)),
                    _ => {
                        msg!("Invalid extra market price flag");
                        return Err(ProgramError::InvalidAccountData);
                    }
                },
            },
            collateral: ReserveCollateral {
                mint_pubkey: Pubkey::new_from_array(*collateral_mint_pubkey),
                mint_total_supply: u64::from_le_bytes(*collateral_mint_total_supply),
                supply_pubkey: Pubkey::new_from_array(*collateral_supply_pubkey),
            },
            config: ReserveConfig {
                optimal_utilization_rate,
                max_utilization_rate: max(
                    optimal_utilization_rate,
                    u8::from_le_bytes(*config_max_utilization_rate),
                ),
                loan_to_value_ratio: u8::from_le_bytes(*config_loan_to_value_ratio),
                liquidation_bonus,
                max_liquidation_bonus,
                liquidation_threshold,
                max_liquidation_threshold,
                min_borrow_rate: u8::from_le_bytes(*config_min_borrow_rate),
                optimal_borrow_rate: u8::from_le_bytes(*config_optimal_borrow_rate),
                max_borrow_rate,
                super_max_borrow_rate: max(
                    max_borrow_rate as u64,
                    u64::from_le_bytes(*config_super_max_borrow_rate),
                ),
                fees: ReserveFees {
                    borrow_fee_wad: u64::from_le_bytes(*config_fees_borrow_fee_wad),
                    flash_loan_fee_wad: u64::from_le_bytes(*config_fees_flash_loan_fee_wad),
                    host_fee_percentage: u8::from_le_bytes(*config_fees_host_fee_percentage),
                },
                deposit_limit: u64::from_le_bytes(*config_deposit_limit),
                borrow_limit: u64::from_le_bytes(*config_borrow_limit),
                fee_receiver: Pubkey::new_from_array(*config_fee_receiver),
                protocol_liquidation_fee: min(
                    u8::from_le_bytes(*config_protocol_liquidation_fee),
                    // the behaviour of this variable changed in v2.0.2 and now represents a
                    // fraction of the total liquidation value that the protocol receives as
                    // a bonus. Prior to v2.0.2, this variable used to represent a percentage of of
                    // the liquidator's bonus that would be sent to the protocol. For safety, we
                    // cap the value here to MAX_PROTOCOL_LIQUIDATION_FEE_DECA_BPS.
                    MAX_PROTOCOL_LIQUIDATION_FEE_DECA_BPS,
                ),
                protocol_take_rate: u8::from_le_bytes(*config_protocol_take_rate),
                added_borrow_weight_bps: u64::from_le_bytes(*config_added_borrow_weight_bps),
                reserve_type: ReserveType::from_u8(config_asset_type[0]).unwrap(),
                scaled_price_offset_bps: i64::from_le_bytes(*config_scaled_price_offset_bps),
                extra_oracle_pubkey: if config_extra_oracle_pubkey == &[0; 32] {
                    None
                } else {
                    Some(Pubkey::new_from_array(*config_extra_oracle_pubkey))
                },
                // this field is added in v2.0.3 and we will never set it to zero. only time it'll
                // the following two fields are added in v2.0.3 and we will never set it to zero. only time they will
                // be zero is when we upgrade from v2.0.2 to v2.0.3. in that case, the correct
                // thing to do is set the value to u64::MAX.
                attributed_borrow_limit_open: {
                    let value = u64::from_le_bytes(*config_attributed_borrow_limit_open);
                    if value == 0 {
                        u64::MAX
                    } else {
                        value
                    }
                },
                attributed_borrow_limit_close: {
                    let value = u64::from_le_bytes(*config_attributed_borrow_limit_close);
                    if value == 0 {
                        u64::MAX
                    } else {
                        value
                    }
                },
            },
            rate_limiter: RateLimiter::unpack_from_slice(rate_limiter)?,
            attributed_borrow_value: unpack_decimal(attributed_borrow_value),
        })
    }
}

#[async_trait]
impl TransactionParserTrait for Solend {
    fn get_name(&self) -> &'static str {
        "Solend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SOLEND_PROTOCOL_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accts = decoded_transaction
            .iter_accounts()
            .filter(|p| p.owner_program == Some(SOLEND_PROTOCOL_ID));
        for acct in accts {
            let post_acct_data = acct
                .unpack_post_datum()?
                .context("Cannot unpack post datum")?;

            if post_acct_data.len() != RESERVE_LEN {
                continue;
            }

            let pre_acct_data = acct
                .unpack_pre_datum()?
                .context("Cannot unpack pre datum")?;

            let reserve_pre = Reserve::unpack_from_slice(&pre_acct_data)?;
            let pre_supply = reserve_pre.collateral.mint_total_supply;
            let reserve_post = Reserve::unpack_from_slice(&post_acct_data)?;
            let post_supply = reserve_post.collateral.mint_total_supply;

            if pre_supply != post_supply {
                let ctoken_mint_pubkey = reserve_post.liquidity.mint_pubkey;
                let mint_pubkey = reserve_post.liquidity.supply_pubkey;
                let total_underlying_amount: u128 = reserve_post.liquidity.available_amount as u128;
                let total_underlying_amount_decimal =
                    rust_decimal::Decimal::from(total_underlying_amount);
                let post_mint_total_supply_decimal =
                    rust_decimal::Decimal::from(post_supply as u128);
                let mints_qty_per_one_parent_decimal = if post_supply > 0 {
                    total_underlying_amount_decimal / post_mint_total_supply_decimal
                } else {
                    rust_decimal::Decimal::ZERO
                };
                let mints_qty_per_one_parent =
                    mints_qty_per_one_parent_decimal.to_f64().unwrap_or(0.0);
                let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                    time: decoded_transaction.get_block_time(),
                    mint_pubkey: mint_pubkey.to_string(),
                    platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                    mints: vec![ctoken_mint_pubkey.to_string()],
                    mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                    total_underlying_amounts: vec![rust_decimal::Decimal::from(
                        total_underlying_amount,
                    )],
                });
                dooot.push(mint_underlying_dooot);
            }
        }
        Ok(())
    }
}

impl StateSource for Solend {
    fn get_name(&self) -> &'static str {
        "Solend"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
    ) {
        let solend_protocol_pubkey = match Pubkey::from_str(SOLEND_PROTOCOL_ID) {
            Ok(pubkey) => pubkey,
            Err(e) => {
                log::error!("Invalid Solend protocol pubkey: {}", e);
                return;
            }
        };

        let solend_main_pool_vault_pk =
            match Pubkey::from_str("DdZR6zRFiUt4S5mg7AV1uKB2z1f1WzcNYCaTEEWPAuby") {
                Ok(pubkey) => pubkey,
                Err(e) => {
                    log::error!("Invalid Solend main pool vault pubkey: {}", e);
                    return;
                }
            };

        let mut reserve_map = HashMap::new();

        for account in acct_provider.all_accounts() {
            if account.account.owner() != &solend_protocol_pubkey {
                continue;
            }

            let data: &[u8] = account.account.data();

            if data.len() != RESERVE_LEN {
                continue;
            }

            let reserve = match Reserve::unpack_from_slice(data) {
                Ok(reserve) => reserve,
                Err(e) => {
                    log::error!(
                        "Failed to deserialize Reserve for account {}: {}",
                        account.pubkey,
                        e
                    );
                    continue;
                }
            };

            let mint_pubkey = reserve.liquidity.supply_pubkey;
            reserve_map.insert(mint_pubkey, reserve);
        }

        let token_program_pubkey = match Pubkey::from_str(TOKEN_PROGRAM_ID) {
            Ok(pubkey) => pubkey,
            Err(e) => {
                log::error!("Invalid token program pubkey: {}", e);
                return;
            }
        };

        let token_2022_program_pubkey = match Pubkey::from_str(TOKEN_2022_PROGRAM_ID) {
            Ok(pubkey) => pubkey,
            Err(e) => {
                log::error!("Invalid token 2022 program pubkey: {}", e);
                return;
            }
        };

        for acct in acct_provider.all_accounts() {
            if (acct.account.owner() == &token_program_pubkey
                || acct.account.owner() == &token_2022_program_pubkey)
                && reserve_map.contains_key(&acct.pubkey)
            {
                let data = acct.account.data();

                // Determine the correct token program ID based on the account owner
                let token_program_id = if acct.account.owner() == &token_program_pubkey {
                    TOKEN_PROGRAM_ID
                } else {
                    TOKEN_2022_PROGRAM_ID
                };

                let token_account_type = match check_token_account_type(token_program_id, data) {
                    Some(t) => t,
                    None => continue,
                };

                match token_account_type {
                    TokenAccountType::TokenKegTokenAccount
                    | TokenAccountType::TokenT22TokenAccount
                    | TokenAccountType::TokenT22TokenAccountWithExtensions => {
                        let owner_pubkey = match Pubkey::try_from(&data[32..64]) {
                            Ok(pubkey) => pubkey,
                            Err(e) => {
                                log::error!("Failed to parse owner pubkey: {}", e);
                                continue;
                            }
                        };

                        if owner_pubkey != solend_main_pool_vault_pk {
                            continue;
                        }

                        let reserve = match reserve_map.get(&acct.pubkey) {
                            Some(reserve) => reserve,
                            None => {
                                log::error!("Reserve not found for account {}", acct.pubkey);
                                continue;
                            }
                        };

                        let supply = reserve.collateral.mint_total_supply;
                        let ctoken_mint_pubkey = reserve.liquidity.mint_pubkey;
                        let mint_pubkey = reserve.liquidity.supply_pubkey;
                        let total_underlying_amount: u128 =
                            reserve.liquidity.available_amount as u128;
                        let total_underlying_amount_decimal =
                            rust_decimal::Decimal::from(total_underlying_amount);
                        let mint_total_supply_decimal = rust_decimal::Decimal::from(supply as u128);
                        let mints_qty_per_one_parent_decimal = if supply > 0 {
                            total_underlying_amount_decimal / mint_total_supply_decimal
                        } else {
                            rust_decimal::Decimal::ZERO
                        };
                        let mints_qty_per_one_parent =
                            mints_qty_per_one_parent_decimal.to_f64().unwrap_or(0.0);
                        let time = match convert_blocktime_to_micros(
                            acct_provider.get_block_time(),
                            Some(0),
                            None,
                        ) {
                            Ok(time) => time,
                            Err(e) => {
                                log::error!("Failed to convert block time: {}", e);
                                continue;
                            }
                        };
                        let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                            time,
                            mint_pubkey: mint_pubkey.to_string(),
                            platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                            mints: vec![ctoken_mint_pubkey.to_string()],
                            mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                            total_underlying_amounts: vec![rust_decimal::Decimal::from(
                                total_underlying_amount,
                            )],
                        });
                        let _ = tx.send(mint_underlying_dooot);
                    }
                    _ => continue,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };

    #[tokio::test]
    async fn test_solend_transactions() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let parser = Solend;
        let step_utils = Rc::new(StepUtils::new(None));

        // Read all JSON files in the ./tests/solend/ directory
        let paths = fs::read_dir("./tests/solend/").unwrap();

        for entry in paths {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                println!("Processing file: {:?}", path);
                let message_json = fs::read_to_string(&path).unwrap();
                let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
                let mut dooot = vec![];
                match parser
                    .invoke(
                        &decoded_txn,
                        &mut dooot,
                        cache.clone(),
                        rpc.clone(),
                        &step_utils,
                    )
                    .await
                {
                    Ok(_) => {
                        println!("Success processing transaction: {:?}", path);
                    }
                    Err(e) => {
                        println!("Error processing transaction: {:?}, error: {:?}", path, e);
                    }
                }
            }
        }
    }
}
