use crate::lending::solend::state::Reserve;
use anyhow::{Context, Result};
use async_trait::async_trait;
use rust_decimal::prelude::ToPrimitive;
use std::{collections::HashMap, str::FromStr, sync::mpsc::SyncSender};

use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingsGlobalDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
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
        _ts_cache: &impl TimeSeriesCacheLike,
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
            let pre_supply = reserve_pre.liquidity.available_amount;
            let reserve_post = Reserve::unpack_from_slice(&post_acct_data)?;
            let post_supply = reserve_post.liquidity.available_amount;

            if pre_supply != post_supply {
                let ctoken_mint_pubkey = reserve_post.collateral.mint_pubkey;
                let mint_pubkey = reserve_post.collateral.supply_pubkey;
                let total_underlying_amount = reserve_post.collateral.mint_total_supply;
                let total_underlying_amount = rust_decimal::Decimal::from(total_underlying_amount);
                let post_mint_total_supply = rust_decimal::Decimal::from(post_supply);
                let mints_qty_per_one_parent = if post_supply > 0 {
                    total_underlying_amount / post_mint_total_supply
                } else {
                    rust_decimal::Decimal::ZERO
                };
                let mints_qty_per_one_parent = mints_qty_per_one_parent
                    .to_f64()
                    .context("Failed to convert mints_qty_per_one_parent to f64")?;

                let mint_underlying_dooot =
                    Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                        time: decoded_transaction.get_block_time(),
                        mint_pubkey: mint_pubkey.to_string(),
                        platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                        mints: vec![ctoken_mint_pubkey.to_string()],
                        mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                        total_underlying_amounts: vec![total_underlying_amount],
                        discriminant_id: acct.pubkey.to_string(),
                    });
                dooot.push(mint_underlying_dooot);
            }
        }
        Ok(())
    }
}

impl StateSource for Solend {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let solend_protocol_pubkey = match Pubkey::from_str(SOLEND_PROTOCOL_ID) {
            Ok(pubkey) => pubkey,
            Err(_e) => {
                return Err(anyhow::anyhow!("Invalid Solend protocol pubkey"));
            }
        };

        let solend_main_pool_vault_pk =
            match Pubkey::from_str("DdZR6zRFiUt4S5mg7AV1uKB2z1f1WzcNYCaTEEWPAuby") {
                Ok(pubkey) => pubkey,
                Err(_e) => {
                    return Err(anyhow::anyhow!("Invalid Solend main pool vault pubkey"));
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

            let mint_pubkey = reserve.collateral.supply_pubkey;
            reserve_map.insert(mint_pubkey, (account.pubkey, reserve));
        }

        let token_program_pubkey = match Pubkey::from_str(TOKEN_PROGRAM_ID) {
            Ok(pubkey) => pubkey,
            Err(_e) => {
                return Err(anyhow::anyhow!("Invalid token program pubkey"));
            }
        };

        let token_2022_program_pubkey = match Pubkey::from_str(TOKEN_2022_PROGRAM_ID) {
            Ok(pubkey) => pubkey,
            Err(_e) => {
                return Err(anyhow::anyhow!("Invalid token 2022 program pubkey"));
            }
        };

        for acct in acct_provider.all_accounts() {
            if (acct.account.owner() == &token_program_pubkey
                || acct.account.owner() == &token_2022_program_pubkey)
                && reserve_map.contains_key(&acct.pubkey)
            {
                let data = acct.account.data();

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

                        let (reserve_pubkey, reserve) = match reserve_map.get(&acct.pubkey) {
                            Some(reserve) => reserve,
                            None => {
                                log::error!("Reserve not found for account {}", acct.pubkey);
                                continue;
                            }
                        };

                        let supply = reserve.liquidity.available_amount;
                        let ctoken_mint_pubkey = reserve.collateral.mint_pubkey;
                        let mint_pubkey = reserve.collateral.supply_pubkey;
                        let total_underlying_amount = reserve.collateral.mint_total_supply;
                        let total_underlying_amount_decimal =
                            rust_decimal::Decimal::from(total_underlying_amount);
                        let mint_total_supply_decimal = rust_decimal::Decimal::from(supply);
                        let mints_qty_per_one_parent_decimal = if supply > 0 {
                            total_underlying_amount_decimal / mint_total_supply_decimal
                        } else {
                            rust_decimal::Decimal::ZERO
                        };
                        let mints_qty_per_one_parent = mints_qty_per_one_parent_decimal
                            .to_f64()
                            .context("Failed to convert mints_qty_per_one_parent to f64")?;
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
                        let mint_underlying_dooot =
                            Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                                time,
                                mint_pubkey: mint_pubkey.to_string(),
                                platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                                mints: vec![ctoken_mint_pubkey.to_string()],
                                mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                                total_underlying_amounts: vec![rust_decimal::Decimal::from(
                                    total_underlying_amount,
                                )],
                                discriminant_id: reserve_pubkey.to_string(),
                            });
                        let _ = tx.send(mint_underlying_dooot);
                    }
                    _ => continue,
                }
            }
        }
        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "Solend"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    #[tokio::test]
    async fn invoke_test() {
        let cache = SimpleMemCache::new(None).await;
        let path = "./tests/solend/solend.json";
        let message_json = fs::read_to_string(path).unwrap();
        let json_val: serde_json::Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = Solend;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();

        let Dooot::MintUnderlyingsGlobal(underlying) = &dooot[0] else {
            panic!("Expected a MintUnderlyings dooot");
        };
        let expected_mint_pubkey = "B1ATuYXNkacjjJS78MAmqu8Lu8PvEPt51u4oBasH1m1g".to_string();
        let expected_mints = vec!["5h6ssFpeDeRbzsEHDbTQNH7nVGgsKrZydxdSTnLm6QdV".to_string()];
        let expected_mints_qty_per_one_parent = 1.4939118750548577f64;
        let expected_total_underlying_amounts = rust_decimal::Decimal::from(491438466262391u64);

        let actual_mint_pubkey = &underlying.mint_pubkey;
        let actual_mints = &underlying.mints;
        let actual_mints_qty_per_one_parent = &underlying.mints_qty_per_one_parent[0];
        let actual_total_underlying_amounts = &underlying.total_underlying_amounts[0];

        assert_eq!(actual_mint_pubkey, &expected_mint_pubkey);
        assert_eq!(actual_mints, &expected_mints);
        assert_eq!(
            actual_mints_qty_per_one_parent,
            &expected_mints_qty_per_one_parent
        );
        assert_eq!(
            actual_total_underlying_amounts,
            &expected_total_underlying_amounts
        );
    }
}
