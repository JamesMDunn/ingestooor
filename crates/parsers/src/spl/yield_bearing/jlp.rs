use crate::staking::marinade::MARINADE_STATE;
use crate::state_source::AccountProvider;
use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Context;
use anyhow::{Ok, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::sync::mpsc::SyncSender;
use step_ingestooor_idl_gens::flash_trade_gen::flash_trade::accounts::Pool;
use step_ingestooor_sdk::dooot::yield_bearing::YieldBearingGlobalDooot;
use step_ingestooor_sdk::utils::step_account_reader::StepAccountReader;
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingsGlobalDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub struct JLP;

pub const POOL_STATE_PK: &str = "5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq";
pub const JLP_MINT: &str = "27G8MtK7VtTcCHkpASjSDdkWWYfoqT6ggEuKidVJidD4";
pub const PERPETUALS_PROGRAM_ID: &str = "PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu";

#[async_trait]
impl TransactionParserTrait for JLP {
    fn get_name(&self) -> &'static str {
        "Flash Trade Staking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::AccountId(
            POOL_STATE_PK.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let mut accounts = txn
            .iter_accounts_filtered(|a| a.pubkey == POOL_STATE_PK)
            .filter(|a| a.datum_changed);

        for acct in accounts {
            let data = match acct.unpack_post_datum()? {
                Some(d) => d,
                None => {
                    log::warn!(
                        "Missing post datum (could be closed) for account {}",
                        acct.pubkey
                    );
                    continue;
                }
            };
            let mut reader = StepAccountReader::new(&data[8..]);
            reader.move_index_to(308);
            let apr_u64 = reader.read_next_le_u64()?;
            let apr = apr_u64.checked_div(100).expect("failed to decode apr") as f64;

            let apr_dooot = YieldBearingGlobalDooot {
                time: txn.get_block_time(),
                yield_bearing_mint: JLP_MINT.to_string(),
                program_pubkey: PERPETUALS_PROGRAM_ID.to_string(),
                apr,
            };
            dooot.push(Dooot::YieldBearingGlobal(apr_dooot));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::{
        structs::simple_mem_cache::SimpleMemCache, utils::test_utils::init_test_extras_bare,
    };

    use super::*;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_test() {
        let cache = SimpleMemCache::new(None).await;
        let path = "./tests/jlp/jlp.json";
        let message_json = fs::read_to_string(path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser: JLP = JLP;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        println!("{:?}", dooot);
        assert_eq!(dooot.len(), 1);
        
    }
}
