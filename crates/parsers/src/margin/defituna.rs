use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use step_ingestooor_idl_gens::defituna_gen::defituna::accounts::{TunaPosition, Vault};
use step_ingestooor_sdk::{
    dooot::Dooot,
    trait_defs::{cache::TimeSeriesCacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};

pub const DEFITUNA_PROGRAM_ID: &str = "tuna4uSQZncNeeiAMKbstuxA9CUkHH6HmC64wgmnogD";

const VAULT_DISCRIMINATOR: &[u8] = &[0xd3, 0x08, 0xe8, 0x2b, 0x02, 0x98, 0x75, 0x77];
const TUNA_POSITION_DISCRIMINATOR: &[u8] = &[0x4c, 0xc5, 0xa1, 0x33, 0xe8, 0x0f, 0x89, 0xdc];

pub struct DefiTuna;

#[async_trait]
impl TransactionParserTrait for DefiTuna {
    fn get_name(&self) -> &'static str {
        "DefiTuna"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            DEFITUNA_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let acct_iter = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(DEFITUNA_PROGRAM_ID));

        for acct in acct_iter {
            let Some(data) = acct.unpack_post_datum()? else {
                continue;
            };

            let Some(disc) = data.get(..8) else {
                continue;
            };

            match disc {
                VAULT_DISCRIMINATOR => {
                    let vault = Vault::deserialize(&mut &data[8..])?;
                    println!("Interest rate of {}: {}", acct.pubkey, vault.interest_rate)
                }
                TUNA_POSITION_DISCRIMINATOR => {
                    let pos = TunaPosition::deserialize(&mut &data[8..])?;
                    println!("Tuna position of {}: {:?}", acct.pubkey, pos);
                }
                _ => continue,
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, trait_defs::transaction::TransactionLike,
        utils::test_utils::init_test_extras_bare,
    };

    use crate::{margin::defituna::DefiTuna, TransactionParserTrait};

    #[tokio::test]
    async fn lending_deposit() {
        let file = fs::read_to_string("./tests/defituna/deposit_lend.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;

        let parser = DefiTuna {};
        parser
            .invoke(&txn, &mut vec![], &cache, &step_utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn position_update() {
        let file = fs::read_to_string("./tests/defituna/claim_pos_rewards.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;

        let parser = DefiTuna {};
        parser
            .invoke(&txn, &mut vec![], &cache, &step_utils)
            .await
            .unwrap();
    }

    #[test]
    fn interest_rate() {
        // valut.interest_rate = The interest rate of the vault per seconds. (1<<60) / 31536000 = 1152921504606846976 / 31536000 = 100% annually.
        let rate = 14623560433u64;
        let annual_rate = rate * 31536000;
        println!("Annual rate: {}", annual_rate);

        let annual_rate_f64 = annual_rate as f64;
        let annual_rate_f64 = annual_rate_f64 / (1u64 << 60) as f64;
        println!("Annual rate: {}", annual_rate_f64);
    }
}
