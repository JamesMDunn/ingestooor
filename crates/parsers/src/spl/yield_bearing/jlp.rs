use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Ok;
use async_trait::async_trait;
use num_traits::ToPrimitive;
use rust_decimal::Decimal;
use step_ingestooor_sdk::dooot::yield_bearing::YieldBearingGlobalDooot;
use step_ingestooor_sdk::dooot::Dooot;
use step_ingestooor_sdk::utils::step_account_reader::StepAccountReader;
use step_ingestooor_sdk::{
    trait_defs::cache::TimeSeriesCacheLike, trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

pub struct JLP;

pub const POOL_STATE_PK: &str = "5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq";
pub const JLP_MINT: &str = "27G8MtK7VtTcCHkpASjSDdkWWYfoqT6ggEuKidVJidD4";
pub const PERPETUALS_PROGRAM_ID: &str = "PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu";

#[async_trait]
impl TransactionParserTrait for JLP {
    fn get_name(&self) -> &'static str {
        "JLP APR"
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
        let accounts = txn.iter_accounts_filtered(|a| a.pubkey == POOL_STATE_PK);

        for acct in accounts {
            println!("acct {:#?}", acct);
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
            let apr_dec = Decimal::from(apr_u64)
                .checked_div(Decimal::new(100, 0))
                .expect("failed to divide");
            let apr_f64 = apr_dec.to_f64().expect("failed to convert apr_dec"); //weekly apr
            let apr_dooot = YieldBearingGlobalDooot {
                time: txn.get_block_time(),
                yield_bearing_mint: JLP_MINT.to_string(),
                program_pubkey: PERPETUALS_PROGRAM_ID.to_string(),
                apr: apr_f64,
            };
            dooot.push(Dooot::YieldBearingGlobal(apr_dooot));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_test() {
        let path = "./tests/jlp/jlp.json";
        let message_json = fs::read_to_string(path).unwrap();
        let f_json: DecodedTransaction = DecodedTransaction::from_rabbit_message_json(
            serde_json::from_str(&message_json).unwrap(),
        )
        .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JLP = JLP;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        println!("{:?}", dooot);
        assert_eq!(dooot.len(), 1);
    }
}
