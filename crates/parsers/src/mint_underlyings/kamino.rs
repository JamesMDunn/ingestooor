use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::kamino_vaults_gen::InstructionUnion;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        step_utils::StepUtils,
        util_fns::{get_partially_decoded_variant, unpack_mint_any_size},
    },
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
        _step_utils: Arc<StepUtils>,
    ) -> Result<()> {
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
                        "Unknown ix variant for Kamino vaults. Bytes: {:?} Sig: {}",
                        &ix_bytes[..8],
                        txn.get_signature(),
                    );
                    continue;
                }
            };

            let token_a_mint: String;
            let token_b_mint: String;

            let shares_mint: String;

            let vault_a_addr: String;
            let vault_b_addr: String;

            // Only get vault data for instructions that **change** the vaults
            match ix_decoded {
                InstructionUnion::Deposit(_) => {
                    token_a_mint = part_dec.accounts[12].clone();
                    token_b_mint = part_dec.accounts[13].clone();
                    shares_mint = part_dec.accounts[15].clone();
                    vault_a_addr = part_dec.accounts[7].clone();
                    vault_b_addr = part_dec.accounts[8].clone();
                }
                InstructionUnion::DepositAndInvest(_) => {
                    token_a_mint = part_dec.accounts[16].clone();
                    token_b_mint = part_dec.accounts[17].clone();
                    shares_mint = part_dec.accounts[19].clone();
                    vault_a_addr = part_dec.accounts[7].clone();
                    vault_b_addr = part_dec.accounts[8].clone();
                }
                InstructionUnion::SingleTokenDepositWithMin(_) => {
                    token_a_mint = part_dec.accounts[12].clone();
                    token_b_mint = part_dec.accounts[13].clone();
                    shares_mint = part_dec.accounts[15].clone();
                    vault_a_addr = part_dec.accounts[7].clone();
                    vault_b_addr = part_dec.accounts[8].clone();
                }
                InstructionUnion::SingleTokenDepositAndInvestWithMin(_) => {
                    token_a_mint = part_dec.accounts[16].clone();
                    token_b_mint = part_dec.accounts[17].clone();
                    shares_mint = part_dec.accounts[19].clone();
                    vault_a_addr = part_dec.accounts[7].clone();
                    vault_b_addr = part_dec.accounts[8].clone();
                }
                InstructionUnion::Withdraw(_) => {
                    token_a_mint = part_dec.accounts[15].clone();
                    token_b_mint = part_dec.accounts[16].clone();
                    shares_mint = part_dec.accounts[18].clone();
                    vault_a_addr = part_dec.accounts[8].clone();
                    vault_b_addr = part_dec.accounts[9].clone();
                }
                _ => continue,
            }

            let vault_a_post_balance = txn
                .get_post_token_account_balance(&vault_a_addr)?
                .ok_or_else(|| anyhow!("Missing vault A data"))?;
            let vault_b_post_balance = txn
                .get_post_token_account_balance(&vault_b_addr)?
                .ok_or_else(|| anyhow!("Missing vault B data"))?;

            let shares_mint_data = txn
                .get_account_data_after(&shares_mint)?
                .ok_or_else(|| anyhow!("Missing mint data"))?;
            let ktoken_supply = unpack_mint_any_size(&shares_mint_data)?.supply;

            let amt_token_a_per_parent = (vault_a_post_balance as f64) / (ktoken_supply as f64);
            let amt_token_b_per_parent = (vault_b_post_balance as f64) / (ktoken_supply as f64);

            let mint_underlying_rows = Schema::MintUnderlyings(MintUnderlyingSchema {
                mint_pubkey: shares_mint.clone(),
                platform_program_pubkey: KAMINO_VAULTS_PROGRAM_ID.into(),
                mints: vec![token_a_mint, token_b_mint],
                mints_qty_per_one_parent: vec![amt_token_a_per_parent, amt_token_b_per_parent],
                time: txn.get_blocktime_as_naive_datetime()?,
                total_underlying_amounts: vec![
                    Decimal::from(vault_a_post_balance),
                    Decimal::from(vault_b_post_balance),
                ],
            });

            schema.push(mint_underlying_rows);
        }

        Ok(())
    }
}
