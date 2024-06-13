use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use fixed::types::I80F48;
use step_ingestooor_idl_gens::marginfi_gen::{Balance, Bank, InstructionUnion, MarginfiAccount};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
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
        _schema: &mut Vec<Schema>,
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

            let lending_account_addr: &str;
            let bank_addr: &str;

            match ix_decoded {
                InstructionUnion::LendingAccountDeposit(_) => {
                    // todo!();
                    log::warn!("Deposit from MarginFi");
                    lending_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountBorrow(_) => {
                    // todo!();
                    log::warn!("Borrow from MarginFi");
                    lending_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountLiquidate(_) => {
                    // todo!();
                    log::warn!("Liquidate from MarginFi");
                    lending_account_addr = &part_dec.accounts[5];
                    bank_addr = &part_dec.accounts[2]; // I think? Otherwise is 1
                }
                InstructionUnion::LendingAccountRepay(_) => {
                    // todo!();
                    log::warn!("Repay from MarginFi");
                    lending_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountWithdraw(_) => {
                    // todo!();
                    log::warn!("Withdraw from MarginFi");
                    lending_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                _ => continue,
            }

            let lending_acct = txn
                .get_account_data_after(lending_account_addr)?
                .map(|bytes| MarginfiAccount::try_from_slice(&bytes[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing lending account post datum"))?;

            let bank_acct = txn
                .get_account_data_after(bank_addr)?
                .map(|bytes| Bank::try_from_slice(&bytes[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing bank account post datum"))?;

            println!("{}", txn.get_signature());
            let deposits = Self::get_deposits_for_bank(&bank_acct);
            let user = lending_acct.authority;

            let user_balance = Self::get_balance_for_bank(&lending_acct, bank_addr);

            if user.to_string() == "qUeL7JzC52V1DvvPkqnMd74QjThWtSJY5G1PkKv1ur7" {
                log::error!("Got quellen");
                if let Some(balance) = user_balance {
                    log::error!("User balance: {:?}", balance);
                    let shares: I80F48 = balance.asset_shares.into();
                    log::error!("{:?}", shares);
                }
            }

            // let bal: I80F48 = lending_acct.lending_account.balances[0].asset_shares.into();

            // log::warn!("Lending account data: {:?}", lending_acct);
            // log::warn!("Bank account data: {:?}", bank_acct);
        }

        Ok(())
    }
}

impl MarginFi {
    pub fn get_deposits_for_bank(bank: &Bank) -> u64 {
        let asv: I80F48 = bank.asset_share_value.into();
        println!("asv: {asv:?}");

        let tas: I80F48 = bank.total_asset_shares.into();
        println!("{tas:?}");

        let r = asv * tas;

        println!("{r:?}");

        0
    }

    pub fn get_balance_for_bank<'a>(
        lending_acc: &'a MarginfiAccount,
        bank_pk: &'a str,
    ) -> Option<&'a Balance> {
        lending_acc
            .lending_account
            .balances
            .iter()
            .find(|bal| bal.bank_pk.to_string() == bank_pk)
    }
}
