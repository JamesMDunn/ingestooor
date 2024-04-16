use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use log::warn;
use step_ingestooor_idl_gens::kamino_vaults_gen::{self, InstructionUnion};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
    trait_defs::{
        cache::CacheLike,
        transaction::{get_grouped_instructions, TransactionLike},
    },
    utils::util_fns::get_partially_decoded_variant,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const KAMINO_VAULTS_PROGRAM_ID: &str = "6LtLpnUFNByNXLyCoK9wA2MykKAmQNZKBdY8s47dehDc";

pub struct KaminoVaults;

#[async_trait]
impl TransactionParserTrait for KaminoVaults {
    fn get_name(&self) -> &'static str {
        "Kamino"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            KAMINO_VAULTS_PROGRAM_ID.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
    ) -> Result<()> {
        let grouped = get_grouped_instructions(txn, |ix| {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                return false;
            };

            if part_dec.program_id != KAMINO_VAULTS_PROGRAM_ID {
                return false;
            }

            let Ok(ix_bytes) = bs58::decode(&part_dec.data).into_vec() else {
                log::warn!("Failed to decode Kamino vaults ix bytes");
                return false;
            };

            let ix_decoded = match InstructionUnion::try_from_slice(&ix_bytes) {
                Ok(union) => union,
                Err(_) => {
                    log::warn!(
                        "Unknown ix variant for Kamino vaults. Bytes: {:?}",
                        &ix_bytes[..8]
                    );
                    return false;
                }
            };

            match ix_decoded {
                InstructionUnion::Deposit(_) => true,
                InstructionUnion::DepositAndInvest(_) => true,
                InstructionUnion::Invest(_) => true,
                InstructionUnion::OpenLiquidityPosition(_) => true,
                InstructionUnion::SingleTokenDepositWithMin(_) => true,
                InstructionUnion::SingleTokenDepositAndInvestWithMin(_) => true,
                InstructionUnion::Withdraw(_) => true,
                InstructionUnion::ExecutiveWithdraw(_) => true,
                _ => false,
            }
        });

        for ix in txn.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            if part_dec.program_id != KAMINO_VAULTS_PROGRAM_ID {
                continue;
            }

            let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
            let ix_decoded = match InstructionUnion::try_from_slice(&ix_bytes) {
                Ok(union) => union,
                Err(_) => {
                    log::warn!(
                        "Unknown ix variant for Kamino vaults. Bytes: {:?}",
                        &ix_bytes[..8]
                    );
                    continue;
                }
            };

            let vault_addr: String;
            let token_A_mint: String;
            let token_B_mint: String;
            let shares_mint: String;

            match ix_decoded {
                // InstructionUnion::Deposit(dec_ix) => {
                //     log::warn!(
                //         "DepositIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::DepositAndInvest(dec_ix) => {
                //     log::warn!(
                //         "DepositAndInvestIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::Invest(dec_ix) => {
                //     log::warn!(
                //         "InvestIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::OpenLiquidityPosition(dec_ix) => {
                //     log::warn!(
                //         "OpenLiquidityPositionIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::SingleTokenDepositWithMin(dec_ix) => {
                //     log::warn!(
                //         "SingleTokenDepositWithMinIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::SingleTokenDepositAndInvestWithMin(dec_ix) => {
                //     log::warn!(
                //         "SingleTokenDepositAndInvestWithMinIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                // InstructionUnion::Withdraw(dec_ix) => {
                //     log::warn!(
                //         "WithdrawIx {:?}, Accounts: {:?} {}",
                //         dec_ix,
                //         part_dec.accounts,
                //         txn.get_signature()
                //     );
                // }
                InstructionUnion::ExecutiveWithdraw(dec_ix) => {
                    log::warn!(
                        "ExecutiveWithdrawIx {:?}, Accounts: {:?} {}",
                        dec_ix,
                        part_dec.accounts,
                        txn.get_signature()
                    );
                }
                _ => continue,
            }
        }

        Ok(())
    }
}
