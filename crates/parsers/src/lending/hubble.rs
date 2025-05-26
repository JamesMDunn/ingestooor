use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;
use std::sync::mpsc::SyncSender;
use step_ingestooor_idl_gens::hubble_lending_gen::hubble_lending::accounts::{
    GlobalConfig, UserMetadata,
};
use step_ingestooor_sdk::{
    dooot::{
        lending::{LendingGlobalDooot, LendingUserDooot},
        Dooot,
    },
    trait_defs::{
        cache::TimeSeriesCacheLike,
        discriminatable::Discriminatable,
        transaction::{AccountDatumIterItem, TransactionLike},
    },
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub struct HubbleLend;

pub const HUBBLE_LEND_PROGRAM: &str = "HubbLeXBb7qyLHt3x7gvYaRrxQmmgExb7fCJgDqFuB6T";

#[async_trait]
impl TransactionParserTrait for HubbleLend {
    fn get_name(&self) -> &'static str {
        "HubbleLend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            HUBBLE_LEND_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        _dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accounts = get_accounts_data(txn)?;
        println!("accounts: {:#?}", accounts);

        Ok(())
    }
}

impl StateSource for HubbleLend {
    fn get_name(&self) -> &'static str {
        "HubbleLend"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        _tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        // let blocktime = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let hubble_pubkey = Pubkey::from_str(HUBBLE_LEND_PROGRAM)?;
        let acct_iter = acct_provider.program_accounts(hubble_pubkey, None);

        // println!("acct length: {}", acct_iter.count());
        for acct in acct_iter {
            print!(".");
            let data = acct.account.data();
            let Some(discrim) = data.get(..8) else {
                continue;
            };

            if discrim == GlobalConfig::discriminator().1 {
                let data_copy = data[8..].to_vec();
                println!("Found global config acct");
            } else if discrim == UserMetadata::discriminator().1 {
                let data_copy = data[8..].to_vec();
                println!("Found user acct");
            }
        }

        Ok(())
    }
}

// function that gets accounts
#[allow(clippy::type_complexity)]
fn get_accounts_data(
    txn: &impl TransactionLike,
) -> Result<Vec<(AccountDatumIterItem, Option<Vec<u8>>, Option<Vec<u8>>)>> {
    let accounts = txn
        .iter_accounts()
        .map(|a| {
            let unpacked_pre_data = a.unpack_pre_datum().ok().flatten();
            let unpacked_post_data = a.unpack_post_datum().ok().flatten();
            Ok((a, unpacked_pre_data, unpacked_post_data))
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(accounts)
}

#[cfg(test)]
mod tests {
    use crate::lending::hubble::HubbleLend;
    use crate::TransactionParserTrait;
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::dooot::Dooot;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    async fn setup_hubble_test(json_file_name: &str) -> Vec<Dooot> {
        let file_path = format!("./tests/hubble/{}", json_file_name);
        let file = fs::read_to_string(file_path).expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let hubble = HubbleLend;
        let mut dooots = vec![];
        let (step_utils, cache) = init_test_extras_bare().await;

        hubble
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        dooots
    }

    #[tokio::test]
    async fn test_hubble_deposit() {
        let dooots = setup_hubble_test("deposit.json").await;

        println!("Dooots: {:#?}", dooots);
    }
}
