use crate::lending::solend::state::Reserve;
use anyhow::{Context, Result};
use async_trait::async_trait;
use rust_decimal::prelude::ToPrimitive;
use std::{
    collections::HashMap,
    str::FromStr,
    sync::{mpsc::SyncSender, Arc},
};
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
        log::info!("Invoking Solend transaction parser");

        let accts = decoded_transaction
            .iter_accounts()
            .filter(|p| p.owner_program == Some(SOLEND_PROTOCOL_ID));
        for acct in accts {
            log::info!("Processing account: {}", acct.pubkey);

            let post_acct_data = acct
                .unpack_post_datum()?
                .context("Cannot unpack post datum")?;

            if post_acct_data.len() != RESERVE_LEN {
                log::info!(
                    "Account data length mismatch for account: {}",
                    acct.pubkey
                );
                continue;
            }

            let pre_acct_data = acct
                .unpack_pre_datum()?
                .context("Cannot unpack pre datum")?;

            let reserve_pre = Reserve::unpack_from_slice(&pre_acct_data)?;
            let pre_supply = reserve_pre.collateral.mint_total_supply;
            let reserve_post = Reserve::unpack_from_slice(&post_acct_data)?;
            let post_supply = reserve_post.collateral.mint_total_supply;

            log::info!(
                "Pre supply: {}, Post supply: {} for account: {}",
                pre_supply,
                post_supply,
                acct.pubkey
            );

            if pre_supply != post_supply {
                let ctoken_mint_pubkey = reserve_post.liquidity.mint_pubkey;
                let mint_pubkey = reserve_post.liquidity.supply_pubkey;
                let total_underlying_amount: u128 = reserve_post.liquidity.available_amount as u128;
                let total_underlying_amount = rust_decimal::Decimal::from(total_underlying_amount);
                let post_mint_total_supply = rust_decimal::Decimal::from(post_supply as u128);
                let mints_qty_per_one_parent = if post_supply > 0 {
                    total_underlying_amount / post_mint_total_supply
                } else {
                    rust_decimal::Decimal::ZERO
                };
                let mints_qty_per_one_parent = mints_qty_per_one_parent.to_f64().unwrap_or(0.0);

                log::info!(
                    "Creating MintUnderlyingDooot with mint_pubkey: {}, ctoken_mint_pubkey: {}",
                    mint_pubkey,
                    ctoken_mint_pubkey
                );

                let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                    time: decoded_transaction.get_block_time(),
                    mint_pubkey: mint_pubkey.to_string(),
                    platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                    mints: vec![ctoken_mint_pubkey.to_string()],
                    mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                    total_underlying_amounts: vec![total_underlying_amount],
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

            let mint_pubkey = reserve.liquidity.supply_pubkey;
            reserve_map.insert(mint_pubkey, reserve);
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
        Ok(())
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

    // Helper function to initialize logging in tests
    fn init_logging() {
        let _ = env_logger::builder()
            .is_test(true)
            .filter_level(log::LevelFilter::Info)
            .try_init();
    }

    #[tokio::test]
    async fn invoke_test() {
        init_logging(); // Initialize logging
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/solend/solend.json";
        let message_json = fs::read_to_string(path).unwrap();
        let json_val: serde_json::Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = Solend;
        parser
            .invoke(
                &decoded_txn,
                &mut dooot,
                cache.clone(),
                rpc.clone(),
                &step_utils,
            )
            .await
            .unwrap();
        log::info!("{:#?}", dooot); // Use log::info! instead of println!
                                    // assert_eq!(dooot.len(), 0);
    }

    #[tokio::test]
    async fn test_solend_transactions() {
        init_logging(); // Initialize logging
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
                log::info!("Processing file: {:?}", path);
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
                        log::info!("Success processing transaction: {:?}", path);
                    }
                    Err(e) => {
                        log::info!("Error processing transaction: {:?}, error: {:?}", path, e);
                    }
                }
            }
        }
    }
}
