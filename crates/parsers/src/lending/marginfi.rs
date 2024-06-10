use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use step_ingestooor_idl_gens::marginfi_gen::{InstructionUnion, LendingAccount};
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

            let lending_account_addr: String;

            match ix_decoded {
                InstructionUnion::LendingAccountDeposit(_) => {
                    // todo!();
                    log::warn!("Deposit from MarginFi");
                    lending_account_addr = part_dec.accounts[1].clone();
                }
                InstructionUnion::LendingAccountBorrow(_) => {
                    // todo!();
                    log::warn!("Borrow from MarginFi");
                    lending_account_addr = part_dec.accounts[1].clone();
                }
                InstructionUnion::LendingAccountLiquidate(_) => {
                    // todo!();
                    log::warn!("Liquidate from MarginFi");
                    lending_account_addr = part_dec.accounts[5].clone();
                }
                InstructionUnion::LendingAccountRepay(_) => {
                    // todo!();
                    log::warn!("Repay from MarginFi");
                    lending_account_addr = part_dec.accounts[1].clone();
                }
                InstructionUnion::LendingAccountWithdraw(_) => {
                    // todo!();
                    log::warn!("Withdraw from MarginFi");
                    lending_account_addr = part_dec.accounts[1].clone();
                }
                _ => continue,
            }

            let lending_acct_data = txn
                .get_account_data_after(&lending_account_addr)?
                .map(|bytes| LendingAccount::try_from_slice(&bytes[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing lending account post datum"))?;
        }

        Ok(())
    }
}
