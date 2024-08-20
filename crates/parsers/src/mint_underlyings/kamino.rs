use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::{
    kamino_vaults_gen::InstructionUnion,
    meteora_dlmm_gen,
    orca_whirlies_gen::{self},
    raydium_clmm_gen, RefFromByteRef,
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
    amm::{
        clmm::{orca::OrcaWhirlies, raydium::RaydiumCLMM},
        dlmm::meteora::MeteoraDLMM,
    },
    TransactionParserFilter, TransactionParserTrait,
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

            let token_a_mint: &str;
            let token_b_mint: &str;

            let shares_mint: &str;

            let vault_a_addr: &str;
            let vault_b_addr: &str;

            let tick_array_lower: &str;
            let tick_array_upper: &str;

            // Only get vault data for instructions that **change** the vaults
            match ix_decoded {
                InstructionUnion::Deposit(_) => {
                    token_a_mint = &part_dec.accounts[12];
                    token_b_mint = &part_dec.accounts[13];
                    shares_mint = &part_dec.accounts[15];
                    vault_a_addr = &part_dec.accounts[7];
                    vault_b_addr = &part_dec.accounts[8];
                    tick_array_lower = &part_dec.accounts[5];
                    tick_array_upper = &part_dec.accounts[6];
                }
                InstructionUnion::DepositAndInvest(_) => {
                    token_a_mint = &part_dec.accounts[16];
                    token_b_mint = &part_dec.accounts[17];
                    shares_mint = &part_dec.accounts[19];
                    vault_a_addr = &part_dec.accounts[7];
                    vault_b_addr = &part_dec.accounts[8];
                    tick_array_lower = &part_dec.accounts[11];
                    tick_array_upper = &part_dec.accounts[12];
                }
                InstructionUnion::SingleTokenDepositWithMin(_) => {
                    token_a_mint = &part_dec.accounts[12];
                    token_b_mint = &part_dec.accounts[13];
                    shares_mint = &part_dec.accounts[15];
                    vault_a_addr = &part_dec.accounts[7];
                    vault_b_addr = &part_dec.accounts[8];
                    tick_array_lower = &part_dec.accounts[5];
                    tick_array_upper = &part_dec.accounts[6];
                }
                InstructionUnion::SingleTokenDepositAndInvestWithMin(_) => {
                    token_a_mint = &part_dec.accounts[16];
                    token_b_mint = &part_dec.accounts[17];
                    shares_mint = &part_dec.accounts[19];
                    vault_a_addr = &part_dec.accounts[7];
                    vault_b_addr = &part_dec.accounts[8];
                    tick_array_lower = &part_dec.accounts[11];
                    tick_array_upper = &part_dec.accounts[12];
                }
                InstructionUnion::Withdraw(_) => {
                    token_a_mint = &part_dec.accounts[14];
                    token_b_mint = &part_dec.accounts[15];
                    shares_mint = &part_dec.accounts[17];
                    vault_a_addr = &part_dec.accounts[7];
                    vault_b_addr = &part_dec.accounts[8];
                    tick_array_lower = &part_dec.accounts[5];
                    tick_array_upper = &part_dec.accounts[6];
                }
                _ => continue,
            }

            let pool_addr = &part_dec.accounts[3];
            let pool_data = txn
                .get_account_data_after(pool_addr)?
                .ok_or_else(|| anyhow!("Missing pool post datum"))?;

            let position_addr = &part_dec.accounts[4];
            let position_data = txn
                .get_account_data_after(position_addr)?
                .ok_or_else(|| anyhow!("Missing position post datum"))?;

            let kamino_underlying_info =
                KaminoUnderlyingPlatform::try_from_slice(&pool_data[8..], &position_data[8..])?;

            let token_holdings = match kamino_underlying_info {
                KaminoUnderlyingPlatform::OrcaInfo(boxed_state) => {
                    let pool = boxed_state.0;
                    let position = boxed_state.1;
                    OrcaWhirlies::get_token_amounts_from_position(&pool, &position)
                }
                KaminoUnderlyingPlatform::RaydiumInfo(boxed_state) => {
                    let pool = boxed_state.0;
                    let position = boxed_state.1;
                    RaydiumCLMM::get_token_amounts_from_position(&pool, &position)
                }
                KaminoUnderlyingPlatform::MeteoraInfo(position) => {
                    let lower_bin_array_data = txn
                        .get_account_data_after(tick_array_lower)?
                        .ok_or_else(|| anyhow!("Missing lower bin array"))?;

                    let lower_bin_array =
                        meteora_dlmm_gen::BinArray::from_bytes(&lower_bin_array_data[8..])
                            .map_err(|e| anyhow!(e))?;

                    let upper_bin_array_data = txn
                        .get_account_data_after(tick_array_upper)?
                        .ok_or_else(|| anyhow!("Missing upper bin array"))?;

                    let upper_bin_array =
                        meteora_dlmm_gen::BinArray::from_bytes(&upper_bin_array_data[8..])
                            .map_err(|e| anyhow!(e))?;

                    let bin_arrays = vec![lower_bin_array, upper_bin_array];

                    MeteoraDLMM::get_token_holdings_for_position(&bin_arrays, position)
                }
            };

            let vault_a_post_balance = txn
                .get_post_token_account_balance(vault_a_addr)?
                .ok_or_else(|| anyhow!("Missing vault A balance"))?;
            let vault_b_post_balance = txn
                .get_post_token_account_balance(vault_b_addr)?
                .ok_or_else(|| anyhow!("Missing vault B balance"))?;

            let shares_mint_data = txn
                .get_account_data_after(shares_mint)?
                .ok_or_else(|| anyhow!("Missing mint data"))?;
            let ktoken_supply = unpack_mint_any_size(&shares_mint_data)?.supply;

            let (amt_token_a_per_parent, amt_token_b_per_parent) = if ktoken_supply == 0 {
                (0.0, 0.0)
            } else {
                (
                    (vault_a_post_balance as f64 + token_holdings.0 as f64)
                        / (ktoken_supply as f64),
                    (vault_b_post_balance as f64 + token_holdings.1 as f64)
                        / (ktoken_supply as f64),
                )
            };

            let mint_underlying_rows = Schema::MintUnderlyings(MintUnderlyingSchema {
                mint_pubkey: shares_mint.to_string(),
                platform_program_pubkey: KAMINO_VAULTS_PROGRAM_ID.into(),
                mints: vec![token_a_mint.to_string(), token_b_mint.to_string()],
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
pub enum KaminoUnderlyingPlatform<'a> {
    MeteoraInfo(&'a meteora_dlmm_gen::PositionV2),
    OrcaInfo(Box<(orca_whirlies_gen::Whirlpool, orca_whirlies_gen::Position)>),
    RaydiumInfo(
        Box<(
            raydium_clmm_gen::PoolState,
            raydium_clmm_gen::PersonalPositionState,
        )>,
    ),
}

impl<'a> KaminoUnderlyingPlatform<'a> {
    pub fn try_from_slice(pool_bytes: &[u8], position_bytes: &'a [u8]) -> Result<Self> {
        // let meteora_pool = meteora_dlmm_gen::LbPair::try_from_slice(pool_bytes);
        let meteora_position = meteora_dlmm_gen::PositionV2::from_bytes(position_bytes);
        if let Ok(meteora_position) = meteora_position {
            return Ok(KaminoUnderlyingPlatform::MeteoraInfo(meteora_position));
        }

        let orca_pool = orca_whirlies_gen::Whirlpool::try_from_slice(pool_bytes);
        let orca_position = orca_whirlies_gen::Position::try_from_slice(position_bytes);
        if let (Ok(orca_pool), Ok(orca_position)) = (orca_pool, orca_position) {
            return Ok(KaminoUnderlyingPlatform::OrcaInfo(Box::new((
                orca_pool,
                orca_position,
            ))));
        }

        let raydium_pool = raydium_clmm_gen::PoolState::try_from_slice(pool_bytes);
        let raydium_position =
            raydium_clmm_gen::PersonalPositionState::try_from_slice(position_bytes);
        if let (Ok(raydium_pool), Ok(raydium_position)) = (raydium_pool, raydium_position) {
            return Ok(KaminoUnderlyingPlatform::RaydiumInfo(Box::new((
                raydium_pool,
                raydium_position,
            ))));
        }

        Err(anyhow!(
            "Unknown Kamino platform variant. Perhaps Kamino now supports a new type of CLMM?"
        ))
    }
}
