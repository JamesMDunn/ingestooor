use std::sync::Arc;

use anyhow::{anyhow, Result};

use async_trait::async_trait;
use log::debug;
use rust_decimal::Decimal;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        constants::{
            STEP_MINT, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID, XSTEP_MINT, XSTEP_PROGRAM_ID,
            XSTEP_VAULT,
        },
        step_utils::StepUtils,
        util_fns::{get_parsed_variant, unpack_mint_any_size},
    },
};
use tokio::sync::Mutex;

pub struct XStepStaking;

const VAULT_BALANCE_CACHE_KEY: &str = "xstep_vault_amount";
const XSTEP_SUPPLY_CACHE_KEY: &str = "xstep_supply";

#[async_trait]
impl crate::TransactionParserTrait for XStepStaking {
    fn get_name(&self) -> &'static str {
        "xStep staking"
    }
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![
            crate::TransactionParserFilter::AccountId(XSTEP_MINT.to_string()),
            crate::TransactionParserFilter::AccountId(XSTEP_VAULT.to_string()),
        ]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        // Check for transfers to/from ANYxx
        // Check for mint or burns of xSTEP
        // Use the cache to store the xSTEP supply and the vault balance
        // We only want to read the cache if one value **CHANGES** at some point during the txn,
        // Otherwise we'd get the same ratio values over and over again for unrelated txns
        let mut supply: Option<u64> = None;
        let mut vault_balance: Option<u64> = None;
        for ix in decoded_transaction.get_flattened_ixs() {
            let parsed = get_parsed_variant(ix.instruction);
            if parsed.is_none() {
                continue;
            }
            let parsed_ix = parsed.unwrap();
            if parsed_ix.program_id != TOKEN_PROGRAM_ID
                && parsed_ix.program_id != TOKEN_2022_PROGRAM_ID
            {
                continue;
            }

            let Some(ix_type) = parsed_ix.parsed.get("type").and_then(|v| v.as_str()) else {
                continue;
            };

            match ix_type {
                "burn" | "burnChecked" | "mintTo" | "mintToChecked" => {
                    // Can be burn or mint of xSTEP
                    // Not using the parsed enum variants this way to avoid 4 match arms that are exactly the same
                    if supply.is_some() {
                        // Already found
                        continue;
                    }
                    let mint = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("mint"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No mint found in parsed mint/burn instruction?? {}",
                            decoded_transaction.get_signature()
                        ))?;
                    if mint != XSTEP_MINT {
                        continue;
                    }
                    let mint_data = decoded_transaction
                        .get_account_data_after(XSTEP_MINT)?
                        .ok_or(anyhow!(
                            "xSTEP mint not found in datums when a mint/burn was made with it: {}",
                            decoded_transaction.get_signature()
                        ))?;
                    let mint_data = unpack_mint_any_size(&mint_data)?;
                    let supply_val = mint_data.supply;
                    supply = Some(supply_val);
                }
                "transfer" | "transferChecked" => {
                    // Can be transfer to or from ANYxx...
                    if vault_balance.is_some() {
                        // Already found
                        continue;
                    }
                    let source = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("source"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No source found in parsed transfer instruction?? {}",
                            decoded_transaction.get_signature()
                        ))?;
                    let destination = parsed_ix
                        .parsed
                        .get("info")
                        .and_then(|v| v.get("destination"))
                        .and_then(|v| v.as_str())
                        .ok_or(anyhow!(
                            "No destination found in parsed transfer instruction?? {}",
                            decoded_transaction.get_signature()
                        ))?;
                    if source != XSTEP_VAULT && destination != XSTEP_VAULT {
                        continue;
                    }
                    vault_balance =
                        decoded_transaction.get_post_token_account_balance(XSTEP_VAULT)?;
                }
                _ => continue,
            }

            if supply.is_some() && vault_balance.is_some() {
                // We have all the data we need now, no need to keep looking
                break;
            }
        }

        // Do some things with the cache as needed
        // This branching is so that we only grab the lock as few times as needed, and release immediately
        if supply.is_some() || vault_balance.is_some() {
            // If we have one value but not the other, check the cache
            let mut cache = cache.lock().await;
            if supply.is_none() || vault_balance.is_none() {
                if supply.is_none() {
                    supply = cache.get(XSTEP_SUPPLY_CACHE_KEY).await?;
                }
                if vault_balance.is_none() {
                    vault_balance = cache.get(VAULT_BALANCE_CACHE_KEY).await?;
                }
            }

            // Write what we have to cache
            if let Some(supply) = supply {
                cache
                    .set(
                        XSTEP_SUPPLY_CACHE_KEY,
                        supply,
                        decoded_transaction.get_block_time().and_utc().timestamp(),
                        None,
                    )
                    .await?;
            }
            if let Some(vault_balance) = vault_balance {
                cache
                    .set(
                        VAULT_BALANCE_CACHE_KEY,
                        vault_balance,
                        decoded_transaction.get_block_time().and_utc().timestamp(),
                        None,
                    )
                    .await?;
            }
        }

        if let Some(supply) = supply {
            if let Some(vault_balance) = vault_balance {
                let amt_per_parent = (vault_balance as f64) / (supply as f64);
                debug!(
                    "Got xSTEP supply: {}, vault balance: {} for sig: {}",
                    supply,
                    vault_balance,
                    decoded_transaction.get_signature()
                );
                schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
                    mint_pubkey: XSTEP_MINT.to_owned(),
                    platform_program_pubkey: XSTEP_PROGRAM_ID.to_owned(),
                    mints: vec![STEP_MINT.to_owned()],
                    mints_qty_per_one_parent: vec![amt_per_parent],
                    time: decoded_transaction.get_block_time(),
                    total_underlying_amounts: vec![Decimal::from(vault_balance)],
                }));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn check_ratio_values() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let txn_json = fs::read_to_string("tests/xstep/full_stake_ix.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = XStepStaking;
        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 1);

        let Schema::MintUnderlyings(mint_underlying) = &schema[0] else {
            panic!("Expected MintUnderlyings schema, got something else");
        };

        let data_after = decoded_txn
            .get_account_data_after(XSTEP_MINT)
            .unwrap()
            .unwrap();
        let mint = unpack_mint_any_size(&data_after).unwrap();

        let expected_xstep_supply = 78059409046533168u64;
        let expected_vault_balance = Decimal::from(102639597561177566u64);

        assert_eq!(mint.supply, expected_xstep_supply);
        assert_eq!(
            mint_underlying.total_underlying_amounts[0],
            expected_vault_balance
        );
    }
}
