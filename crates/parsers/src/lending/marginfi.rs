use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use fixed::types::I80F48;
use rust_decimal::{prelude::Zero, Decimal};
use step_ingestooor_idl_gens::marginfi_gen::{Balance, Bank, InstructionUnion, MarginfiAccount};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        lending::{LendingGStateSchema, LendingUStateSchema},
        Schema,
    },
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const MARGINFI_PROGRAM: &str = "MFv2hWf31Z9kbCa1snEPYctwafyhdvnV7FZnsebVacA";

pub struct MarginFi;

#[async_trait]
impl TransactionParserTrait for MarginFi {
    fn get_name(&self) -> &'static str {
        "MarginFi"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            MARGINFI_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc_client: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        for ix in txn.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            if part_dec.program_id != MARGINFI_PROGRAM {
                continue;
            }

            let ix_bytes_decoded = bs58::decode(&part_dec.data).into_vec()?;
            let ix_decoded = InstructionUnion::try_from_slice(&ix_bytes_decoded)?;

            let user_account_addr: &str;
            let bank_addr: &str;

            match ix_decoded {
                InstructionUnion::LendingAccountDeposit(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountBorrow(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountLiquidate(_) => {
                    user_account_addr = &part_dec.accounts[5];
                    bank_addr = &part_dec.accounts[2];
                }
                InstructionUnion::LendingAccountRepay(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountWithdraw(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                _ => continue,
            }

            let lending_acct = txn
                .get_account_data_after(user_account_addr)?
                .map(|bytes| MarginfiAccount::try_from_slice(&bytes[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing lending account post datum"))?;

            let bank_acct = txn
                .get_account_data_after(bank_addr)?
                .map(|bytes| Bank::try_from_slice(&bytes[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing bank account post datum"))?;

            // One day these will work :( ....
            // let lending_acct = bytemuck::try_from_bytes::<MarginfiAccount>(&lending_acct_data[8..])
            //     .map_err(|err| {
            //         anyhow!("Failed to deserialize lending account post datum ({err:?})")
            //     })?;

            // let bank_acct =
            //     bytemuck::try_from_bytes::<Bank>(&bank_acct_data[8..]).map_err(|err| {
            //         anyhow!("Failed to deserialize bank account post datum ({err:?})")
            //     })?;

            let (total_deposits, total_borrows) = Self::get_bank_token_totals(&bank_acct);

            let blocktime = txn.get_blocktime_as_naive_datetime()?;
            let mint = bank_acct.mint.to_string();

            let (lending_apr, borrow_apr, ..) = bank_acct.get_rates().unwrap_or_default();

            let supply_apr = lending_apr.to_num::<f64>();
            let borrow_apr = borrow_apr.to_num::<f64>();

            let global_lending_state = Schema::LendingGState(LendingGStateSchema {
                mint: mint.clone(),
                platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                time: blocktime,
                total_borrows,
                total_deposits,
                borrow_apr,
                supply_apr,
            });

            schema.push(global_lending_state);

            let (user_deposits, user_borrows) =
                Self::get_user_balance_for_bank(&lending_acct, bank_addr)
                    .map(|balance| Self::get_user_balance_token_amounts(balance, &bank_acct))
                    // No balance found, so user must have withdrew all/repaid all, etc. Record 0s
                    .unwrap_or((Decimal::zero(), Decimal::zero()));

            let user_lending_state = Schema::LendingUState(LendingUStateSchema {
                borrows: user_borrows,
                deposits: user_deposits,
                time: blocktime,
                platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                mint,
                user_pubkey: lending_acct.authority.to_string(),
            });

            schema.push(user_lending_state);
        }

        Ok(())
    }
}

impl MarginFi {
    #[inline]
    pub fn get_bank_token_totals(bank: &Bank) -> (Decimal, Decimal) {
        let asset_share_value: I80F48 = bank.asset_share_value.into();
        let liability_share_value: I80F48 = bank.liability_share_value.into();

        let total_asset_shares: I80F48 = bank.total_asset_shares.into();
        let total_liability_shares: I80F48 = bank.total_liability_shares.into();

        let total_asset_shares_val = asset_share_value * total_asset_shares;
        let total_liability_shares_val = liability_share_value * total_liability_shares;

        let total_asset_shares_val = Self::i80f48_to_decimal(total_asset_shares_val);
        let total_liability_shares_val = Self::i80f48_to_decimal(total_liability_shares_val);

        (total_asset_shares_val, total_liability_shares_val)
    }

    #[inline]
    pub fn get_user_balance_token_amounts(
        user_balance: &Balance,
        bank: &Bank,
    ) -> (Decimal, Decimal) {
        let asset_share_value: I80F48 = bank.asset_share_value.into();
        let liability_share_value: I80F48 = bank.liability_share_value.into();

        let user_asset_shares: I80F48 = user_balance.asset_shares.into();
        let user_liability_shares: I80F48 = user_balance.liability_shares.into();

        let user_asset_shares_val = asset_share_value * user_asset_shares;
        let user_liability_shares_val = liability_share_value * user_liability_shares;

        let user_asset_shares_val = Self::i80f48_to_decimal(user_asset_shares_val);
        let user_liability_shares_val = Self::i80f48_to_decimal(user_liability_shares_val);

        (user_asset_shares_val, user_liability_shares_val)
    }

    #[inline]
    pub fn i80f48_to_decimal(value: I80F48) -> Decimal {
        // Shift out the decimal portion of the I80F*48*
        let val = value.to_bits() >> 48;
        Decimal::from(val)
    }

    #[inline]
    pub fn get_user_balance_for_bank<'a>(
        lending_acc: &'a MarginfiAccount,
        bank_pk: &str,
    ) -> Option<&'a Balance> {
        lending_acc
            .lending_account
            .balances
            .iter()
            .find(|bal| bal.bank_pk.to_string() == bank_pk)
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
        let (cache, rpc, utils) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/marginfi/deser.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut schema = vec![];
        let parser = MarginFi;

        parser
            .invoke(&decoded, &mut schema, cache, rpc, &utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_deserialization_2() {
        let (cache, rpc, utils) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/marginfi/deser_2.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut schema = vec![];
        let parser = MarginFi;

        parser
            .invoke(&decoded, &mut schema, cache, rpc, &utils)
            .await
            .unwrap();
    }
}
