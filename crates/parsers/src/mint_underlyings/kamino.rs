use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::{prelude::ToPrimitive, Decimal};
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

use crate::{amm::dlmm::meteora::MeteoraDLMM, TransactionParserFilter, TransactionParserTrait};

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
                KaminoUnderlyingPlatformInfo::try_pool_and_position_from_slice(
                    &pool_data,
                    &position_data,
                )?;

            let mut mint_underlying_rows = MintUnderlyingSchema {
                mint_pubkey: shares_mint.to_string(),
                platform_program_pubkey: KAMINO_VAULTS_PROGRAM_ID.into(),
                mints: vec![],
                mints_qty_per_one_parent: vec![],
                time: txn.get_blocktime_as_naive_datetime()?,
                total_underlying_amounts: vec![],
            };

            let vault_a_post_balance = txn
                .get_post_token_account_balance(vault_a_addr)?
                .ok_or_else(|| anyhow!("Missing vault A balance"))?;
            let vault_b_post_balance = txn
                .get_post_token_account_balance(vault_b_addr)?
                .ok_or_else(|| anyhow!("Missing vault B balance"))?;

            let mut total_a: u64 = vault_a_post_balance;
            let mut total_b: u64 = vault_b_post_balance;

            let shares_mint_data = txn
                .get_account_data_after(shares_mint)?
                .ok_or_else(|| anyhow!("Missing mint data"))?;
            let ktoken_supply = unpack_mint_any_size(&shares_mint_data)?.supply;

            match kamino_underlying_info {
                KaminoUnderlyingPlatformInfo::MeteoraInfo(position) => {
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

                    let (token_a, token_b) =
                        MeteoraDLMM::get_token_holdings_for_position(&bin_arrays, position);

                    total_a += token_a;
                    total_b += token_b;
                }
                KaminoUnderlyingPlatformInfo::OrcaInfo(boxed_state) => {
                    let position = &boxed_state.1;
                    let position_mint = position.position_mint.to_string();
                    let position_qty = Decimal::ONE;

                    mint_underlying_rows.mints.push(position_mint);

                    let pos_qty_per_parent = if ktoken_supply == 0 {
                        0.0
                    } else {
                        (position_qty / Decimal::from(ktoken_supply))
                            .to_f64()
                            .ok_or_else(|| anyhow!("Failed to convert position qty to f64"))?
                    };

                    mint_underlying_rows
                        .mints_qty_per_one_parent
                        .push(pos_qty_per_parent);
                    mint_underlying_rows
                        .total_underlying_amounts
                        .push(position_qty);
                }
                KaminoUnderlyingPlatformInfo::RaydiumInfo(boxed_state) => {
                    let position = &boxed_state.1;
                    let position_mint = position.nft_mint.to_string();
                    let position_qty = Decimal::ONE;

                    mint_underlying_rows.mints.push(position_mint);

                    let pos_qty_per_parent = if ktoken_supply == 0 {
                        0.0
                    } else {
                        (position_qty / Decimal::from(ktoken_supply))
                            .to_f64()
                            .ok_or_else(|| anyhow!("Failed to convert position qty to f64"))?
                    };

                    mint_underlying_rows
                        .mints_qty_per_one_parent
                        .push(pos_qty_per_parent);
                    mint_underlying_rows
                        .total_underlying_amounts
                        .push(position_qty);
                }
            }

            mint_underlying_rows.mints.push(token_a_mint.to_string());
            mint_underlying_rows.mints.push(token_b_mint.to_string());

            let (amt_token_a_per_parent, amt_token_b_per_parent) = if ktoken_supply == 0 {
                (0.0, 0.0)
            } else {
                (
                    (total_a as f64) / (ktoken_supply as f64),
                    (total_b as f64) / (ktoken_supply as f64),
                )
            };

            mint_underlying_rows
                .mints_qty_per_one_parent
                .push(amt_token_a_per_parent);
            mint_underlying_rows
                .mints_qty_per_one_parent
                .push(amt_token_b_per_parent);

            mint_underlying_rows
                .total_underlying_amounts
                .push(Decimal::from(total_a));
            mint_underlying_rows
                .total_underlying_amounts
                .push(Decimal::from(total_b));

            schema.push(Schema::MintUnderlyings(mint_underlying_rows));
        }

        Ok(())
    }
}

#[derive(Debug)]
pub enum KaminoUnderlyingPlatformInfo<'a> {
    MeteoraInfo(&'a meteora_dlmm_gen::PositionV2),
    OrcaInfo(Box<(orca_whirlies_gen::Whirlpool, orca_whirlies_gen::Position)>),
    RaydiumInfo(
        Box<(
            raydium_clmm_gen::PoolState,
            raydium_clmm_gen::PersonalPositionState,
        )>,
    ),
}

impl<'a> KaminoUnderlyingPlatformInfo<'a> {
    pub fn try_pool_and_position_from_slice(
        pool_full_bytes: &[u8],
        position_full_bytes: &'a [u8],
    ) -> Result<Self> {
        let position_disc = &position_full_bytes[..8].try_into()?;
        match *position_disc {
            meteora_dlmm_gen::PositionV2::DISCRIMINATOR => {
                let meteora_position = bytemuck::try_from_bytes::<meteora_dlmm_gen::PositionV2>(
                    &position_full_bytes[8..],
                );
                match meteora_position {
                    Ok(meteora_position) => {
                        return Ok(KaminoUnderlyingPlatformInfo::MeteoraInfo(meteora_position));
                    }
                    Err(e) => Err(anyhow!("Failed to parse Meteora position {e}")),
                }
            }
            orca_whirlies_gen::Position::DISCRIMINATOR => {
                let orca_pool = orca_whirlies_gen::Whirlpool::try_from_slice(&pool_full_bytes[8..]);
                let orca_position =
                    orca_whirlies_gen::Position::try_from_slice(&position_full_bytes[8..]);

                match (orca_pool, orca_position) {
                    (Ok(orca_pool), Ok(orca_position)) => {
                        return Ok(KaminoUnderlyingPlatformInfo::OrcaInfo(Box::new((
                            orca_pool,
                            orca_position,
                        ))));
                    }
                    (Err(e), _) => Err(anyhow!("Failed to parse Orca pool {e}")),
                    (_, Err(e)) => Err(anyhow!("Failed to parse Orca position {e}")),
                }
            }
            raydium_clmm_gen::PersonalPositionState::DISCRIMINATOR => {
                let raydium_pool =
                    raydium_clmm_gen::PoolState::try_from_slice(&pool_full_bytes[8..]);
                let raydium_position = raydium_clmm_gen::PersonalPositionState::try_from_slice(
                    &position_full_bytes[8..],
                );

                match (raydium_pool, raydium_position) {
                    (Ok(raydium_pool), Ok(raydium_position)) => {
                        return Ok(KaminoUnderlyingPlatformInfo::RaydiumInfo(Box::new((
                            raydium_pool,
                            raydium_position,
                        ))));
                    }
                    (Err(e), _) => Err(anyhow!("Failed to parse Raydium pool {e}")),
                    (_, Err(e)) => Err(anyhow!("Failed to parse Raydium position {e}")),
                }
            }

            _ => Err(anyhow!(
                "Unknown Kamino platform variant. Perhaps Kamino now supports a new type of CLMM?"
            )),
        }
    }
}
