use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::{
    kamino_vaults_gen::{InstructionUnion, WhirlpoolStrategy},
    meteora_dlmm_gen,
    orca_whirlies_gen::{self, Whirlpool}, raydium_clmm_gen,
};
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

use crate::{
     TransactionParserFilter,
    TransactionParserTrait,
};

pub const KAMINO_VAULTS_PROGRAM_ID: &str = "6LtLpnUFNByNXLyCoK9wA2MykKAmQNZKBdY8s47dehDc";

pub struct KaminoVaults;

#[async_trait]
impl TransactionParserTrait for KaminoVaults {
    fn get_name(&self) -> &'static str {
        "Kamino Vaults"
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
        _step_utils: &StepUtils,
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

            let position_addr = part_dec.accounts[4].clone();

            let position_data = txn
                .get_account_data_after(&position_addr)?
                .ok_or_else(|| anyhow!("Missing position post datum"))?;

            let position = KaminoPositionAccount::try_from_slice(&position_data[8..])?;

            // log::warn!("{:?}", position);

            // match position {
            //     KaminoPositionAccount::MeteoraPosition(pos) => {
            //         pos.
            //     },
            //     _ => continue
            // };

            let vault_a_post_balance = txn
                .get_post_token_account_balance(&vault_a_addr)?
                .ok_or_else(|| anyhow!("Missing vault A data"))?;
            let vault_b_post_balance = txn
                .get_post_token_account_balance(&vault_b_addr)?
                .ok_or_else(|| anyhow!("Missing vault B data"))?;

            let strat = part_dec.accounts[1].clone();
            let strat_data = txn
                .get_account_data_after(&strat)?
                .map(|b| WhirlpoolStrategy::try_from_slice(&b[8..]))
                .transpose()?
                .ok_or_else(|| anyhow!("Missing strategy post datum"))?;

            // let token_a_amount = strat_data.token_a_amounts;
            // let token_b_amount = strat_data.token_b_amounts;

            // log::warn!("Token A amount: {}, vault balance: {}", token_a_amount, vault_a_post_balance);
            // log::warn!("Token B amount: {}, vault balance: {}", token_b_amount, vault_b_post_balance);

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

#[derive(Debug)]
pub enum KaminoPositionAccount {
    MeteoraPosition(meteora_dlmm_gen::PositionV2),
    OrcaPosition(orca_whirlies_gen::Position),
    RaydiumPosition(raydium_clmm_gen::PersonalPositionState),
}

impl KaminoPositionAccount {
    pub fn try_from_slice(bytes: &[u8]) -> Result<Self> {
        let meteora = meteora_dlmm_gen::PositionV2::try_from_slice(bytes);
        if let Ok(meteora) = meteora {
            return Ok(KaminoPositionAccount::MeteoraPosition(meteora));
        }

        let orca = orca_whirlies_gen::Position::try_from_slice(bytes);
        if let Ok(orca) = orca {
            return Ok(KaminoPositionAccount::OrcaPosition(orca));
        }

        let raydium = raydium_clmm_gen::PersonalPositionState::try_from_slice(bytes);
        if let Ok(raydium) = raydium {
            return Ok(KaminoPositionAccount::RaydiumPosition(raydium));
        }

        Err(anyhow!("Unknown Kamino position account variant. Perhaps Kamino now supports a new type of CLMM?"))
    }

    // pub fn get_invested_tokens_amount(&self) {
    //     match self {
    //         Self::MeteoraPosition(meteora) => {
                
    //         }
    //         Self::OrcaPosition(orca) => {

    //         }
    //         Self::RaydiumPosition(raydium) => {

    //         }
    //     }
    // }
}
