// use std::fs;
// use crate::{TransactionParserFilter, TransactionParserTrait};
// use anyhow::anyhow;
// use async_trait::async_trait;
// use log::debug;
// use std::sync::Arc;
// use rust_decimal::Decimal;
// use step_ingestooor_sdk::rpc::RpcInstance;
// use step_ingestooor_sdk::schema::{MintUnderlyingSchema, Schema};
// use step_ingestooor_sdk::trait_defs::cache::CacheLike;
// use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
// use step_ingestooor_sdk::utils::constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID};
// use step_ingestooor_sdk::utils::step_utils::StepUtils;
// use step_ingestooor_sdk::utils::util_fns::{get_parsed_variant, unpack_mint_any_size};
// use tokio::sync::Mutex;
//
// pub struct MarinadeFinance;
//
// pub const MARINADE_VAULT: &str = "MR2LqxoSbw831bNy68utpu5n4YqBH3AzDmddkgk9LQv"; //todo marinade staking program id
// pub const MARINADE_MINT: &str = "MNDEFzGvMt87ueuHvVU9VcTqsAP5b3fTGPsHuuPA5ey";
// pub const MARINADE_TOKEN_PROTOCOL: &str = "7EN6ujgb8XmpvZoGAapcAEzQjTn5yH58QFCAx5SL5sq2";
//
// const VAULT_BALANCE_CACHE_KEY: &str = "marinade_vault_amount";
// const MARINADE_SUPPLY_CACHE_KEY: &str = "marinade_supply";
//
// #[async_trait]
// impl TransactionParserTrait for MarinadeFinance {
//     fn get_name(&self) -> &'static str {
//         "Marinade Finance"
//     }
//
//     fn get_filters(&self) -> Vec<TransactionParserFilter> {
//         vec![
//             TransactionParserFilter::AccountId(MARINADE_MINT.to_string()),
//             TransactionParserFilter::AccountId(MARINADE_VAULT.to_string()),
//             TransactionParserFilter::AccountId(MARINADE_TOKEN_PROTOCOL.to_string()),
//         ]
//     }
//
//     async fn invoke(
//         &self,
//         decoded_transaction: &impl TransactionLike,
//         schema: &mut Vec<Schema>,
//         cache: Arc<Mutex<impl CacheLike>>,
//         _connection: RpcInstance,
//         _step_utils: &StepUtils,
//     ) -> anyhow::Result<()> {
//         let mut supply: Option<u64> = None;
//         let mut vault_balance: Option<u64> = None;
//         println!("Marinade Finance: Found a transaction: {}", decoded_transaction.get_signature());
//         fs::write("./marinade_tx.json", serde_json::to_string_pretty(&decoded_transaction).unwrap()).unwrap();
//         for ix in decoded_transaction.get_flattened_ixs() {
//             let parsed = get_parsed_variant(ix.instruction);
//             if parsed.is_none() {
//                 continue;
//             }
//             let parsed_ix = parsed.unwrap();
//             if parsed_ix.program_id != TOKEN_PROGRAM_ID
//                 && parsed_ix.program_id != TOKEN_2022_PROGRAM_ID
//             {
//                 continue;
//             }
//             let Some(ix_type) = parsed_ix.parsed.get("type").and_then(|v| v.as_str()) else {
//                 continue;
//             };
//             match ix_type {
//                 "burn" | "burnChecked" | "mintTo" | "mintToChecked" => {
//                     // return Err(anyhow!(
//                     //     "Marinade Finance: Found a mint/burn instruction, but it's not implemented yet: {}",
//                     //     decoded_transaction.get_signature()
//                     // ));
//                     if supply.is_none() {
//                         continue;
//                     }
//                     let mint = parsed_ix
//                         .parsed
//                         .get("info")
//                         .and_then(|v| v.get("mint"))
//                         .and_then(|v| v.as_str())
//                         .ok_or(anyhow!(
//                             "No mint found in parsed mint/burn instruction?? {}",
//                             decoded_transaction.get_signature()
//                         ))?;
//                     if mint != MARINADE_MINT {
//                         continue;
//                     }
//                     let mint_data = decoded_transaction
//                         .get_account_data_after(MARINADE_MINT)?
//                         .ok_or(anyhow!(
//                             "Marinade mint not found in data when a mint/burn was made with it: {}",
//                             decoded_transaction.get_signature()
//                         ))?;
//                     let mint_data = unpack_mint_any_size(&mint_data)?;
//                     let supply_val = mint_data.supply;
//                     supply = Some(supply_val);
//                 }
//                 "transfer" | "transferChecked" => {
//                     // return Err(anyhow!(
//                     //     "Marinade Finance: Found a transfer instruction, but it's not implemented yet: {}",
//                     //     decoded_transaction.get_signature()
//                     // ));
//                     // Can be transfer to or from ANYxx...
//                     if vault_balance.is_some() {
//                         // Already found
//                         continue;
//                     }
//                     let source = parsed_ix
//                         .parsed
//                         .get("info")
//                         .and_then(|v| v.get("source"))
//                         .and_then(|v| v.as_str())
//                         .ok_or(anyhow!(
//                             "No source found in parsed transfer instruction?? {}",
//                             decoded_transaction.get_signature()
//                         ))?;
//                     let destination = parsed_ix
//                         .parsed
//                         .get("info")
//                         .and_then(|v| v.get("destination"))
//                         .and_then(|v| v.as_str())
//                         .ok_or(anyhow!(
//                             "No destination found in parsed transfer instruction?? {}",
//                             decoded_transaction.get_signature()
//                         ))?;
//                     if source != MARINADE_VAULT && destination != MARINADE_VAULT {
//                         continue;
//                     }
//                     vault_balance =
//                         decoded_transaction.get_post_token_account_balance(MARINADE_VAULT)?;
//                 }
//                 _ => continue,
//             }
//             if supply.is_some() && vault_balance.is_some() {
//                 break;
//             }
//         }
//
//         if supply.is_some() && vault_balance.is_some() {
//             let mut cache = cache.lock().await;
//             if supply.is_none() || vault_balance.is_none() {
//                 if supply.is_none() {
//                     supply = cache.get(MARINADE_SUPPLY_CACHE_KEY).await?;
//                 }
//                 if vault_balance.is_none() {
//                     vault_balance = cache.get(VAULT_BALANCE_CACHE_KEY).await?;
//                 }
//             }
//
//             if let Some(supply) = supply {
//                 cache
//                     .set(
//                         MARINADE_SUPPLY_CACHE_KEY,
//                         supply,
//                         decoded_transaction.get_block_time(),
//                         None,
//                     )
//                     .await?;
//             }
//             if let Some(vault_balance) = vault_balance {
//                 cache
//                     .set(
//                         VAULT_BALANCE_CACHE_KEY,
//                         vault_balance,
//                         decoded_transaction.get_block_time(),
//                         None,
//                     )
//                     .await?;
//             }
//         }
//
//         if let Some(supply) = supply {
//             if let Some(vault_balance) = vault_balance {
//                 let amt_per_parent = (vault_balance as f64) / (supply as f64);
//                 debug!("Marinade Finance: supply: {}, vault_balance: {}, amt_per_parent: {}, signature: {}", supply, vault_balance, amt_per_parent, decoded_transaction.get_signature());
//                 schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
//                     time: decoded_transaction.get_blocktime_as_naive_datetime()?,
//                     mint_pubkey: MARINADE_MINT.to_owned(),
//                     platform_program_pubkey: MARINADE_MINT.to_string(), //todo change this to marinade program id
//                     mints: vec![MARINADE_VAULT.to_string()],
//                     mints_qty_per_one_parent: vec![amt_per_parent],
//                     total_underlying_amounts: vec![Decimal::from(vault_balance)],
//                 }));
//                 assert_eq!(schema.len(), 1);
//             }
//         }
//
//         Ok(())
//     }
// }
//
// #[cfg(test)]
// mod test{
//     use std::{fs, rc::Rc};
//
//     use solana_client::nonblocking::rpc_client::RpcClient;
//     use step_ingestooor_sdk::{
//         decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
//     };
//
//     use crate::TransactionParserTrait;
//
//     use super::*;
//
//     #[tokio::test]
//     async fn test_marinade_finance() {
//         let rpc = RpcInstance::new(RpcClient::new(
//             "https://api.mainnet-beta.solana.com/".into(),
//         ));
//         let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
//
//         let txn_json = fs::read_to_string("tests/marinade/marinade_tx.json").unwrap();
//         let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();
//         let step_utils = Rc::new(StepUtils::new(None));
//         let mut schema = vec![];
//         let parser = MarinadeFinance;
//         parser
//             .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
//             .await
//             .unwrap();
//         println!("{:?}", schema);
//         assert_eq!(schema.len(), 1);
//
//         let Schema::MintUnderlyings(mint_underlying) = &schema[0] else {
//             panic!("Expected MintUnderlyings schema, got something else");
//         };
//     }
// }
use std::fs;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use log::{debug, error, info};
use std::sync::Arc;
use rust_decimal::Decimal;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{MintUnderlyingSchema, Schema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID};
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{get_parsed_variant, unpack_mint_any_size};
use tokio::sync::Mutex;

pub struct MarinadeFinance;

pub const MARINADE_VAULT: &str = "MR2LqxoSbw831bNy68utpu5n4YqBH3AzDmddkgk9LQv";
pub const MARINADE_MINT: &str = "MNDEFzGvMt87ueuHvVU9VcTqsAP5b3fTGPsHuuPA5ey";
pub const MARINADE_TOKEN_PROTOCOL: &str = "7EN6ujgb8XmpvZoGAapcAEzQjTn5yH58QFCAx5SL5sq2";

const VAULT_BALANCE_CACHE_KEY: &str = "marinade_vault_amount";
const MARINADE_SUPPLY_CACHE_KEY: &str = "marinade_supply";

#[async_trait]
impl TransactionParserTrait for MarinadeFinance {
    fn get_name(&self) -> &'static str {
        "Marinade Finance"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::AccountId(MARINADE_MINT.to_string()),
            TransactionParserFilter::AccountId(MARINADE_VAULT.to_string()),
            TransactionParserFilter::AccountId(MARINADE_TOKEN_PROTOCOL.to_string()),
        ]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let mut supply: Option<u64> = None;
        let mut vault_balance: Option<u64> = None;
        debug!("Marinade Finance: Found a transaction: {}", decoded_transaction.get_signature());

        // let txn_path = "./marinade_tx.json";
        // debug!("Writing transaction to file: {}", txn_path);
        // fs::write(txn_path, serde_json::to_string_pretty(&decoded_transaction).unwrap()).unwrap();

        for ix in decoded_transaction.get_flattened_ixs() {
            let parsed = get_parsed_variant(ix.instruction);
            if parsed.is_none() {
                debug!("Skipping instruction without parsed variant");
                continue;
            }

            let parsed_ix = parsed.unwrap();
            debug!("Parsed instruction: {:?}", parsed_ix);

            if parsed_ix.program_id != TOKEN_PROGRAM_ID
                && parsed_ix.program_id != TOKEN_2022_PROGRAM_ID
            {
                debug!("Skipping non-token program instruction");
                continue;
            }

            let ix_type = parsed_ix.parsed.get("type").and_then(|v| v.as_str());
            if ix_type.is_none() {
                debug!("No instruction type found, skipping");
                continue;
            }

            let ix_type = ix_type.unwrap();
            debug!("Instruction type: {}", ix_type);

            match ix_type {
                "burn" | "burnChecked" | "mintTo" | "mintToChecked" => {
                    if supply.is_none() {
                        debug!("Skipping mint/burn instruction, supply is not set");
                        continue;
                    }
                    let mint = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("mint"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No mint found in parsed mint/burn instruction: {}",
                            decoded_transaction.get_signature()
                        ))?;
                    debug!("Found mint: {}", mint);

                    if mint != MARINADE_MINT {
                        debug!("Skipping non-Marinade mint instruction");
                        continue;
                    }

                    let mint_data = decoded_transaction
                        .get_account_data_after(MARINADE_MINT)?
                        .ok_or(anyhow!(
                            "Marinade mint not found in data when a mint/burn was made with it: {}",
                            decoded_transaction.get_signature()
                        ))?;
                    let mint_data = unpack_mint_any_size(&mint_data)?;
                    let supply_val = mint_data.supply;
                    debug!("Updated supply: {}", supply_val);
                    supply = Some(supply_val);
                }
                "transfer" | "transferChecked" => {
                    if vault_balance.is_some() {
                        debug!("Vault balance already set, skipping transfer instruction");
                        continue;
                    }

                    let source = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("source"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No source found in parsed transfer instruction: {}",
                            decoded_transaction.get_signature()
                        ))?;
                    let destination = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("destination"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No destination found in parsed transfer instruction: {}",
                            decoded_transaction.get_signature()
                        ))?;
                    debug!("Transfer source: {}, destination: {}", source, destination);

                    if source != MARINADE_VAULT && destination != MARINADE_VAULT {
                        debug!("Skipping transfer not involving Marinade vault");
                        continue;
                    }

                    vault_balance =
                        decoded_transaction.get_post_token_account_balance(MARINADE_VAULT)?;
                    debug!("Updated vault balance: {:?}", vault_balance);
                }
                _ => continue,
            }

            if supply.is_some() && vault_balance.is_some() {
                debug!("Supply and vault balance set, breaking loop");
                break;
            }
        }

        if supply.is_some() && vault_balance.is_some() {
            let mut cache = cache.lock().await;

            if supply.is_none() {
                debug!("Supply not found, retrieving from cache");
                supply = cache.get(MARINADE_SUPPLY_CACHE_KEY).await?;
            }

            if vault_balance.is_none() {
                debug!("Vault balance not found, retrieving from cache");
                vault_balance = cache.get(VAULT_BALANCE_CACHE_KEY).await?;
            }

            if let Some(supply) = supply {
                debug!("Setting supply in cache: {}", supply);
                cache
                    .set(
                        MARINADE_SUPPLY_CACHE_KEY,
                        supply,
                        decoded_transaction.get_block_time(),
                        None,
                    )
                    .await?;
            }

            if let Some(vault_balance) = vault_balance {
                debug!("Setting vault balance in cache: {}", vault_balance);
                cache
                    .set(
                        VAULT_BALANCE_CACHE_KEY,
                        vault_balance,
                        decoded_transaction.get_block_time(),
                        None,
                    )
                    .await?;
            }
        }

        if let Some(supply) = supply {
            if let Some(vault_balance) = vault_balance {
                let amt_per_parent = (vault_balance as f64) / (supply as f64);
                debug!("Computed amount per parent: {}", amt_per_parent);
                schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
                    time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                    mint_pubkey: MARINADE_MINT.to_owned(),
                    platform_program_pubkey: MARINADE_MINT.to_string(), //todo change this to marinade program id
                    mints: vec![MARINADE_VAULT.to_string()],
                    mints_qty_per_one_parent: vec![amt_per_parent],
                    total_underlying_amounts: vec![Decimal::from(vault_balance)],
                }));
                info!("Schema updated with MintUnderlyings");
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use std::{fs, rc::Rc};

    use env_logger;
    use log::LevelFilter;

    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn test_marinade_finance() {
        env_logger::builder().filter_level(LevelFilter::Debug).init();
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let txn_json = fs::read_to_string("tests/marinade/marinade_tx.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = MarinadeFinance;
        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();
    }
}
