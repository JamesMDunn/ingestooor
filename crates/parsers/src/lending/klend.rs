use anyhow::Result;
use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingsGlobalDooot},
    trait_defs::transaction::TransactionLike,
    utils::{step_account_reader::StepAccountReader, step_utils::StepUtils},
};

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const KLEND_VAULT_PROGRAM: &str = "KvauGMspG5k6rtzrqqn7WNn3oZdyKqLKwK2XWQ8FLjd";
pub const KLEND_VAULT_STATE_DISC: &[u8] = &[0xe4, 0xc4, 0x52, 0xa5, 0x62, 0xd2, 0xeb, 0x98];

pub struct KLendVaults;

#[async_trait]
impl TransactionParserTrait for KLendVaults {
    fn get_name(&self) -> &'static str {
        "KLendVaults"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            KLEND_VAULT_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();
        let acct_iter = txn
            .iter_accounts()
            .filter(|a| a.datum_changed && a.post_owner_program == Some(KLEND_VAULT_PROGRAM));

        for acct in acct_iter {
            let datum = acct.unpack_post_datum()?;

            let Some(datum) = datum else {
                continue;
            };

            let mut reader = StepAccountReader::new(&datum);
            reader.advance_unclamped(32 + 32 + 1);
            let vault_mint = reader.read_next_pubkey()?.to_string();
            reader.advance_unclamped(1);
            let vault_token_account = reader.read_next_pubkey()?.to_string();
            reader.advance_unclamped(32);
            let shares_mint = reader.read_next_pubkey()?.to_string();

            let Some(vault_balance) = txn
                .get_post_token_account_balance(&vault_token_account)
                .ok()
                .flatten()
            else {
                continue;
            };

            let Some(shares_supply) = txn.get_token_supply(&shares_mint) else {
                continue;
            };

            let amt_per_parent = if shares_supply == 0 {
                0.0
            } else {
                vault_balance as f64 / shares_supply as f64
            };

            let mu_dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                time,
                mint_pubkey: shares_mint,
                platform_program_pubkey: KLEND_VAULT_PROGRAM.into(),
                mints: vec![vault_mint],
                mints_qty_per_one_parent: vec![amt_per_parent],
                total_underlying_amounts: vec![vault_balance.into()],
                discriminant_id: acct.pubkey.to_string(),
            });

            dooot.push(mu_dooot);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;

    use super::*;

    #[tokio::test]
    async fn deposit() {
        let txn =
            DecodedTransaction::load_rabbit_message_from_file("./tests/kamino/klend_vaults.json")
                .unwrap();

        let mut dooot = Vec::new();
        let step_utils = StepUtils::default();

        let parser = KLendVaults;
        parser.invoke(&txn, &mut dooot, &step_utils).await.unwrap();

        let Dooot::MintUnderlyingsGlobal(mu_dooot) = dooot.first().unwrap() else {
            panic!("expected MintUnderlyingsGlobal");
        };

        println!("mu_dooot: {mu_dooot:?}");

        assert_eq!(
            mu_dooot.mints[0],
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
        );
        assert_eq!(
            mu_dooot.mint_pubkey,
            "7D8C5pDFxug58L9zkwK7bCiDg4kD4AygzbcZUmf5usHS"
        );
    }
}
