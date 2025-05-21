use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
};

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use fixed::types::I80F48;
use rust_decimal::Decimal;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::marginfi_gen::marginfi::{
    accounts::{Bank, MarginfiAccount},
    types::Balance,
};
use step_ingestooor_sdk::{
    dooot::{lending::LendingGlobalDooot, Dooot, LendingUserDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub const NX_LENDING_PROGRAM: &str = "NXFiKimQN3QSL3CDhCXddyVmLfrai8HK36bHKaAzK7g";
pub const NX_LEVERAGE_PROGRAM: &str = "EHBN9YKtMmrZhj8JZqyBQRGqyyeHw5xUB1Q5eAHszuMt";

pub struct Nx;

#[async_trait]
impl TransactionParserTrait for Nx {
    fn get_name(&self) -> &'static str {
        "Nx"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(
                NX_LENDING_PROGRAM.to_string(),
            ), TransactionParserFilter::ProgramId(
                NX_LEVERAGE_PROGRAM.to_string(),
            )
        ]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        println!("we got txn");
        // let time = txn.get_block_time();
        // let accts_iter_lending = txn
        //     .iter_accounts()
        //     .filter(|a| a.owner_program == Some(NX_LENDING_PROGRAM.to_string()));
        let accts_iter = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(NX_LEVERAGE_PROGRAM));

        for acct in accts_iter {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!(
                    "No post datum for MarginFi acct {}, may be closed",
                    acct.pubkey
                );
                continue;
            };
            println!("post {:?}", post)
        }

        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::test_utils::init_test_extras_bare,
    };

    #[tokio::test]
    async fn test_deserialization() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/test.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
    }
}
