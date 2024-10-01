use std::{
    str::FromStr,
    sync::{mpsc::SyncSender, Arc}, time::{SystemTime, UNIX_EPOCH},
};
use std::fs;

use anyhow::{Context, Result};

use async_trait::async_trait;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};
use tokio::sync::Mutex;

use crate::state_source::{AccountProvider, StateSource};

pub struct StakePool;

const SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM: &str =
    "SP12tWFxD9oJsVWNavTTBZvMbA6gkAmxtVgxdqvyvhY";
const STAKE_POOL_PROGRAM_ID: &str = "SPoo1Ku8WFXoNDMHPsrGSTSG1Y47rzgn41SLUNakuHy";

#[async_trait]
impl crate::TransactionParserTrait for StakePool {
    fn get_name(&self) -> &'static str {
        "Stake Pool"
    }
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![
            crate::TransactionParserFilter::ProgramId(
                SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.to_string(),
            ),
            crate::TransactionParserFilter::ProgramId(STAKE_POOL_PROGRAM_ID.to_string()),
        ]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        //hold onto the accounts for later use
        let accounts = decoded_transaction.get_account_keys();

        log::debug!("processing ix");
        println!("processing ix");
        write_txn_to_local_file(decoded_transaction, "stake_pool".to_string());
        println!("txn signature: {}", decoded_transaction.get_signature());
        //get all the stake pool ixs
        for ix in decoded_transaction.get_non_parsed_program_ixs(&[
            SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.to_string(),
            STAKE_POOL_PROGRAM_ID.to_string(),
        ]) {
            //check if is writable
            let stake_account = &ix.accounts[0];
            println!("stake_account: {}", stake_account);
            let pa = accounts
                .iter()
                .find(|a| &a.pubkey == stake_account)
                .context("stake account not in keys")?;
            if !pa.writable {
                continue;
            }
            let pool_acct_data_before = decoded_transaction
                .get_account_data_before(stake_account)?
                .context("didn't find account data for stake account")?;
            let pool_acct_data_after = decoded_transaction
                .get_account_data_after(stake_account)?
                .context("didn't find account data for stake account")?;

            let mint = Pubkey::new_from_array(pool_acct_data_after[162..194].try_into()?);
            println!("mint: {}", mint);
            let vault_after = u64::from_le_bytes(pool_acct_data_after[258..266].try_into()?);
            let supply_after = u64::from_le_bytes(pool_acct_data_after[266..274].try_into()?);
            println!("vault_after: {}", vault_after);
            println!("supply_after: {}", supply_after);

            if pool_acct_data_before.is_empty() {
                if supply_after == 0 {
                    log::debug!("supply is 0");
                    println!("supply is 0");
                    continue;
                }

                let price_per_sol_after = vault_after as f64 / supply_after as f64;
                if price_per_sol_after.is_nan() {
                    println!("price per sol is null");
                    return Err(anyhow::anyhow!("price per sol is null"));
                }
                dooot.push(Dooot::MintUnderlyings(MintUnderlyingDooot {
                    time: decoded_transaction.get_block_time(),
                    mint_pubkey: mint.to_string(),
                    platform_program_pubkey: ix.program_id.to_string(),
                    mints: vec!["So11111111111111111111111111111111111111112".to_string()],
                    mints_qty_per_one_parent: vec![price_per_sol_after],
                    total_underlying_amounts: vec![vault_after.into()],
                }));
            } else {
                let vault_before = u64::from_le_bytes(pool_acct_data_before[258..266].try_into()?);
                let supply_before = u64::from_le_bytes(pool_acct_data_before[266..274].try_into()?);

                let price_per_sol_before = vault_before as f64 / supply_before as f64;
                let price_per_sol_after = vault_after as f64 / supply_after as f64;

                if price_per_sol_after.is_nan() {
                    return Err(anyhow::anyhow!("price per sol is null"));
                }

                if price_per_sol_before != price_per_sol_after {
                    dooot.push(Dooot::MintUnderlyings(MintUnderlyingDooot {
                        time: decoded_transaction.get_block_time(),
                        mint_pubkey: mint.to_string(),
                        platform_program_pubkey: ix.program_id.to_string(),
                        mints: vec!["So11111111111111111111111111111111111111112".to_string()],
                        mints_qty_per_one_parent: vec![price_per_sol_after],
                        total_underlying_amounts: vec![vault_after.into()],
                    }));
                }
            }
        }
        Ok(())
    }
}
fn write_txn_to_local_file(decoded_transaction: &impl TransactionLike, str: String) {
    let signature = decoded_transaction.get_signature();
    let filename = if signature.is_empty() {
        let start = SystemTime::now();
        let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap();
        format!("txn_{}_{}.json", str, since_the_epoch.as_secs())
    } else {
        format!("txn_{}_{}.json", str, signature)
    };
    log::info!("Writing transaction to file: {}", filename);
    fs::write(
        filename,
        serde_json::to_string(decoded_transaction).unwrap(),
    )
    .unwrap();
}

impl StateSource for StakePool {
    fn get_name(&self) -> &'static str {
        "StakePool"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
    ) {
        let program_ids: Vec<String> = vec![
            SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.into(),
            STAKE_POOL_PROGRAM_ID.into(),
        ];
        for program_id in program_ids {
            let accts = acct_provider.program_accounts(
                Pubkey::from_str(&program_id).expect("failed to parse program_id to pubkey"),
                Some(&[
                    0x01u8, 0xe5u8, 0x43u8, 0x29u8, 0x00u8, 0xe0u8, 0x47u8, 0x76u8,
                ]),
            );
            for acct in accts {
                let data = acct.account.data();
                if data.len() != 611 {
                    log::info!("account wrong size {}", acct.pubkey);
                    continue;
                }
                let mint = Pubkey::new_from_array(data[162..194].try_into().expect("mint fail"));
                let vault = u64::from_le_bytes(data[258..266].try_into().expect("vault fail"));
                let supply = u64::from_le_bytes(data[266..274].try_into().expect("supply fail"));

                let price_per_sol = vault as f64 / supply as f64;

                tx.send(Dooot::MintUnderlyings(MintUnderlyingDooot {
                    time: convert_blocktime_to_micros(
                        acct_provider.get_block_time(),
                        Some(0),
                        None,
                    )
                    .unwrap(),
                    mint_pubkey: mint.to_string(),
                    platform_program_pubkey: program_id.to_string(),
                    mints: vec!["So11111111111111111111111111111111111111112".to_string()],
                    mints_qty_per_one_parent: vec![price_per_sol],
                    total_underlying_amounts: vec![vault.into()],
                }))
                .expect("send fail");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use super::*;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, dooot::MintUnderlyingDooot,
    };
    use crate::TransactionParserTrait;
    use step_ingestooor_sdk::structs::simple_mem_cache::SimpleMemCache;

    #[tokio::test]
    async fn test_stake_pool() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        // Load test txn json
        let message_json = fs::read_to_string("./tests/native_staking/txn_stake_pool_3iiwsymnJhKcZD51a1M2x84ixK7sVYtf1R1SLEL7hjBuG3PdR6ByJqchzqnAEw23PbhuqWHMTggLMhR7UEs6Qmui.json").unwrap();
        let json_val = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = StakePool;
        parser
            .invoke(&decoded_txn, &mut dooot, cache, rpc, &step_utils)
            .await
            .unwrap();
        println!("{:?}", dooot);
    }
}
