use std::{
    collections::HashMap,
    str::FromStr,
    sync::{mpsc::SyncSender, Arc},
};

use anyhow::{Context, Result};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use tokio::sync::Mutex;

use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        step_utils::StepUtils,
        util_fns::{check_token_account_type, convert_blocktime_to_micros, TokenAccountType},
    },
};

use crate::{
    state_source::{AccountProvider, StateSource},
    TransactionParserFilter, TransactionParserTrait,
};

pub struct Solend;
pub const SOLEND_PROTOCOL_ID: &str = "So1endDq2YkqhipRh3WViPa8hdiSpxWy6z3Z6tMCpAo";

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct Reserve {
    pub version: u8,
    pub last_update: LastUpdate,
    pub lending_market: Pubkey,
    pub liquidity: ReserveLiquidity,
    pub config: ReserveConfig,
    pub collateral: ReserveCollateral,
    pub name: [u8; 32],
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct LastUpdate {
    pub slot: u64,
    pub stale: bool,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReserveLiquidity {
    pub mint_pubkey: Pubkey,
    pub mint_decimals: u8,
    pub supply_pubkey: Pubkey,
    pub fee_receiver: Pubkey,
    pub oracle_pubkey: Pubkey,
    pub available_amount: u64,
    pub borrowed_amount_wads: u128,
    pub cumulative_borrow_rate_wads: u128,
    pub market_price: u128,
    pub platform_fees: ReservePlatformFees,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReservePlatformFees {
    pub borrow_fee_wad: u64,
    pub flash_loan_fee_wad: u64,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReserveCollateral {
    pub mint_pubkey: Pubkey,
    pub mint_total_supply: u64,
    pub supply_pubkey: Pubkey,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReserveConfig {
    pub optimal_utilization_rate: u8,
    pub loan_to_value_ratio: u8,
    pub liquidation_bonus: u8,
    pub liquidation_threshold: u8,
    pub min_borrow_rate: u8,
    pub optimal_borrow_rate: u8,
    pub max_borrow_rate: u8,
    pub fees: ReserveFees,
    pub deposit_limit: u64,
    pub borrow_limit: u64,
    pub fee_receiver: Pubkey,
    pub protocol_liquidation_fee: u8,
    pub protocol_take_rate: u8,
}

#[derive(BorshDeserialize, BorshSerialize, Debug, Default, Clone)]
pub struct ReserveFees {
    pub borrow_fee_wad: u64,
    pub flash_loan_fee_wad: u64,
    pub host_fee_percentage: u8,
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
        println!("Starting Solend parser invoke function.");

        let accts = decoded_transaction
            .iter_accounts()
            .filter(|p| p.owner_program == Some(SOLEND_PROTOCOL_ID));
        for acct in accts {
            let post_acct_data = acct
                .unpack_post_datum()?
                .context("Cannot unpack post datum")?;

            if post_acct_data.len() != 619 {
                continue;
            }

            let pre_acct_data = acct
                .unpack_pre_datum()?
                .context("Cannot unpack pre datum")?;

            let reserve_pre = Reserve::deserialize(&mut &pre_acct_data[..])?;
            let pre_supply = reserve_pre.collateral.mint_total_supply;
            let reserve_post = Reserve::deserialize(&mut &post_acct_data[..])?;
            let post_supply = reserve_post.collateral.mint_total_supply;

            if pre_supply == post_supply {
                //TODO: check if this is correct
                let ctoken_mint_pubkey = reserve_post.liquidity.mint_pubkey;
                let mint_pubkey = reserve_post.liquidity.supply_pubkey;
                let total_underlying_amount: u128 = reserve_post.liquidity.available_amount as u128;
                let total_underlying_amount_decimal = Decimal::from(total_underlying_amount);
                let post_mint_total_supply_decimal = Decimal::from(post_supply);
                let mints_qty_per_one_parent_decimal = if post_supply > 0 {
                    total_underlying_amount_decimal / post_mint_total_supply_decimal
                } else {
                    Decimal::ZERO
                };
                let mints_qty_per_one_parent =
                    mints_qty_per_one_parent_decimal.to_f64().unwrap_or(0.0);
                let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                    time: decoded_transaction.get_block_time(),
                    mint_pubkey: mint_pubkey.to_string(),
                    platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                    mints: vec![ctoken_mint_pubkey.to_string()],
                    mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                    total_underlying_amounts: vec![Decimal::from(total_underlying_amount)],
                });
                println!(
                    "Constructed MintUnderlyingDooot: {:#?}",
                    mint_underlying_dooot
                );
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
        let solend_protocol_pubkey = Pubkey::from_str(SOLEND_PROTOCOL_ID).unwrap();
        let mut reserve_map = HashMap::new();
        println!("Starting Solend get_state function.");
        // First loop: Filter over Solend accounts, check reserve accounts, and store what you need in the HashMap
        for account in acct_provider.all_accounts() {
            if account.account.owner() != &solend_protocol_pubkey {
                continue;
            }
            println!("Processing account: {}", account.pubkey);
        
            let data = account.account.data();

            if data.len() != 619 {
                continue;
            }
            println!("Data length matched");
            let reserve = match Reserve::deserialize(&mut &data[..]) {
                Ok(reserve) => {
                    println!("reserve from first loop: {:#?}", reserve);
                    reserve
                },
                Err(e) => {
                    println!(
                        "Failed to deserialize Reserve for account {}: {}",
                        account.pubkey, e
                    );
                    continue;
                }
            };

            let mint_pubkey = reserve.liquidity.supply_pubkey;
            println!("mint pubkey inserted successfully {:?}", mint_pubkey);
            reserve_map.insert(mint_pubkey, reserve); // Store reserves using mint pubkey as the key
            println!("reserve map: {:#?}", reserve_map);
        }

        // Second loop: Iterate over all accounts to match against reserve data
        for account in acct_provider.all_accounts() {
            // println!("we're in the second loop lfg!!!!!!!!!");
            if let Some(reserve) = reserve_map.get(&account.pubkey) {
                // println!("reserve from sec loop: {:#?}", reserve);
                // Check if this account's pubkey matches a reserve
                let mint_pubkey = reserve.liquidity.supply_pubkey;
                // println!("mint pk from sec loop: {:?}", mint_pubkey);
                if let Some(mint_account) = acct_provider
                    .all_accounts()
                    .find(|ma| ma.pubkey == mint_pubkey)
                {
                    if let Some(token_account_type) = check_token_account_type(
                        &mint_account.account.owner().to_string(),
                        mint_account.account.data(),
                    ) {
                        // println!("starting to match");
                        println!("account type: {:?}", token_account_type);
                        if matches!(
                            token_account_type,
                            TokenAccountType::TokenKegMint
                                | TokenAccountType::TokenT22Mint
                                | TokenAccountType::TokenT22MintWithExtensions
                        ) {
                            // println!("Token account type matched");
                            let supply = reserve.collateral.mint_total_supply;
                            let ctoken_mint_pubkey = reserve.collateral.mint_pubkey;
                            let total_underlying_amount: u128 =
                                reserve.liquidity.available_amount as u128;
                            let total_underlying_amount_decimal =
                                Decimal::from(total_underlying_amount);
                            let mint_total_supply_decimal = Decimal::from(supply);
                            let mints_qty_per_one_parent_decimal = if supply > 0 {
                                total_underlying_amount_decimal / mint_total_supply_decimal
                            } else {
                                Decimal::ZERO
                            };
                            let mints_qty_per_one_parent =
                                mints_qty_per_one_parent_decimal.to_f64().unwrap_or(0.0);

                            let mint_underlying_dooot =
                                Dooot::MintUnderlyings(MintUnderlyingDooot {
                                    time: convert_blocktime_to_micros(
                                        acct_provider.get_block_time(),
                                        Some(0),
                                        None,
                                    )
                                    .unwrap(),
                                    mint_pubkey: ctoken_mint_pubkey.to_string(),
                                    platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                                    mints: vec![mint_pubkey.to_string()],
                                    mints_qty_per_one_parent: vec![mints_qty_per_one_parent],
                                    total_underlying_amounts: vec![Decimal::from(
                                        total_underlying_amount,
                                    )],
                                });

                            println!(
                                "Constructed MintUnderlyingDooot: {:?}",
                                mint_underlying_dooot
                            );
                            tx.send(mint_underlying_dooot).unwrap();
                        }
                    }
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
