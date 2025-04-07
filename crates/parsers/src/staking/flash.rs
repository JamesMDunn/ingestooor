use crate::state_source::AccountProvider;
use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{Ok, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::sync::mpsc::SyncSender;
use step_ingestooor_idl_gens::flash_trade_gen::Pool;
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingsGlobalDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub struct FlashTrade;

pub const FLASH_PROGRAM_ID: &str = "FLASH6Lo6h3iasJKWDs2F8TkW2UKf3s15C8PMGuVfgBn";
pub const FLASH_POOL_DISC: &[u8] = &[0xf1, 0x9a, 0x6d, 0x04, 0x11, 0xb1, 0x6d, 0xbc];

#[async_trait]
impl TransactionParserTrait for FlashTrade {
    fn get_name(&self) -> &'static str {
        "Flash Trade Staking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::AccountId(
            FLASH_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let accounts = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(FLASH_PROGRAM_ID));
        println!("we got a flash txn");

        for acct in accounts {
            println!("we got related account");
            let data = match acct.unpack_post_datum()? {
                Some(d) => d,
                None => {
                    log::warn!(
                        "FLASH TRADE: Missing post datum (could be closed) for account {}",
                        acct.pubkey
                    );
                    continue;
                }
            };
            println!("txn : {:?}", txn.get_signature());
            println!("acct.pk :{:?}", acct.pubkey);
            write_txn_to_local_file(txn, "flash_outer".to_string());

            if data.starts_with(FLASH_POOL_DISC) {
                println!("flash staking");
                write_txn_to_local_file(txn, "flash_inner".to_string());
                let pool = Pool::try_from_slice(&data[8..])?;
                let aum_usd = Decimal::from(pool.aum_usd);
                let total_supply = Decimal::from(pool.compounding_stats.total_supply);
                let per_price = if total_supply.is_zero() {
                    Decimal::zero()
                } else {
                    aum_usd / total_supply
                };
                let dooot_underlying = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                    time: txn.get_block_time(),
                    mint_pubkey: pool.lp_mint.to_string(),
                    platform_program_pubkey: FLASH_PROGRAM_ID.to_string(),
                    mints: vec![pool.compounding_mint.to_string()],
                    mints_qty_per_one_parent: vec![per_price.to_f64().unwrap_or(0.0)],
                    total_underlying_amounts: vec![total_supply],
                    discriminant_id: acct.pubkey.to_string(),
                });
                println!("doot: {:#?}", dooot_underlying);
                dooot.push(dooot_underlying);
            }
        }

        Ok(())
    }
}

impl StateSource for FlashTrade {
    fn get_name(&self) -> &'static str {
        "FlashTrade"
    }
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let timestamp = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let accts = acct_provider.program_accounts(
            Pubkey::from_str(&FLASH_PROGRAM_ID.to_string())
                .expect("failed to parse program_id to pubkey"),
            Some(FLASH_POOL_DISC),
        );
        for acct in accts {
            let data = acct.account.data();
            if data.len() == 1336 {
                let pool = Pool::try_from_slice(&data[8..])?;
                let aum_usd = Decimal::from(pool.aum_usd);
                let total_supply = Decimal::from(pool.compounding_stats.total_supply);
                let per_price = if total_supply.is_zero() {
                    Decimal::zero()
                } else {
                    aum_usd / total_supply
                };
                let dooot_underlying = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                    time: timestamp,
                    mint_pubkey: pool.lp_mint.to_string(),
                    platform_program_pubkey: FLASH_PROGRAM_ID.to_string(),
                    mints: vec![pool.compounding_mint.to_string()],
                    mints_qty_per_one_parent: vec![per_price.to_f64().unwrap_or(0.0)],
                    total_underlying_amounts: vec![total_supply],
                    discriminant_id: acct.pubkey.to_string(),
                });
                println!("doot: {:#?}", dooot_underlying);
                tx.send(dooot_underlying)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::structs::simple_mem_cache::SimpleMemCache;

    use super::*;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_test() {
        let cache = SimpleMemCache::new(None).await;
        let path = "./tests/marinade/txn_marinade_2LUunymVvw83ZvPtFjxnoyECaR8SEj8M6zoRus2mYVDNvSBSSRMHpBybYU5xVSd5AkNrnPBBGq7PhehZSSPNqH7Y.json";
        let message_json = fs::read_to_string(path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser: FlashTrade = FlashTrade;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);
        println!("dooots {:?}", dooot);

        let dooot = dooot.first().unwrap();
        match dooot {
            Dooot::MintUnderlyingsGlobal(mint_underlying) => {
                assert_eq!(mint_underlying.mint_pubkey, "ccc".to_string());
                assert_eq!(
                    mint_underlying.platform_program_pubkey,
                    FLASH_PROGRAM_ID.to_string()
                );
                assert_eq!(mint_underlying.mints, vec!["SOL_MINT".to_string()]);
                assert_eq!(
                    mint_underlying.mints_qty_per_one_parent,
                    vec![1.2226702269600085]
                );
                assert_eq!(
                    mint_underlying.total_underlying_amounts,
                    vec![Decimal::from(5178226377635173u64)]
                );
            }
            _ => panic!("Expected MintUnderlyings"),
        }
    }
}
use log;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn write_txn_to_local_file(decoded_transaction: &impl TransactionLike, str: String) {
    let signature = decoded_transaction.get_signature();
    let file_name = if signature.is_empty() {
        let start = SystemTime::now();
        let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap();
        format!("txn_{}_{}.json", str, since_the_epoch.as_secs())
    } else {
        format!("txn_{}_{}.json", str, signature)
    };

    log::info!("writing txn to file: {}", file_name);

    // Serialize the transaction and write to the file
    let serialized_txn = serde_json::to_string(decoded_transaction).unwrap();
    fs::write(file_name, serialized_txn).unwrap();
}
