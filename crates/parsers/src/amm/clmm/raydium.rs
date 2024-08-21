use super::utils::mul_rsh;
use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use log::error;
use primitive_types::U256;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use step_ingestooor_idl_gens::raydium_clmm_gen::{
    InstructionUnion, PersonalPositionState, PoolState,
};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{
    CurveType, LPInfoGStateSchema, LPInfoUnderlyingMintVault, LiquidityChangeEventSchema, Schema,
};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::{get_grouped_instructions, TransactionLike};
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::get_partially_decoded_variant;
use tokio::sync::Mutex;

pub struct RaydiumCLMM;

pub const RAYDIUM_CLMM_PROGRAM_ID: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";

impl RaydiumCLMM {
    /// See https://github.com/raydium-io/raydium-clmm/blob/master/programs/amm/src/libraries/liquidity_math.rs
    /// and https://github.com/raydium-io/raydium-clmm/blob/master/programs/amm/src/libraries/tick_math.rs
    #[inline]
    pub fn get_token_amounts_from_position(
        pool: &PoolState,
        position: &PersonalPositionState,
    ) -> (u64, u64) {
        let lower_sqrt_price_x64 = Self::get_sqrt_price_x64_from_tick(position.tick_lower_index);
        let upper_sqrt_price_x64 = Self::get_sqrt_price_x64_from_tick(position.tick_upper_index);
        let current_sqrt_price_x64 = pool.sqrt_price_x64;
        let total_liquidity = position.liquidity;

        Self::get_token_amounts_from_liquidity(
            current_sqrt_price_x64,
            lower_sqrt_price_x64,
            upper_sqrt_price_x64,
            total_liquidity,
        )
    }

    #[inline]
    fn get_token_amounts_from_liquidity(
        current_sqrt_price_x64: u128,
        mut sqrt_price_x64_a: u128,
        mut sqrt_price_x64_b: u128,
        liquidity: u128,
    ) -> (u64, u64) {
        if sqrt_price_x64_a > sqrt_price_x64_b {
            std::mem::swap(&mut sqrt_price_x64_a, &mut sqrt_price_x64_b)
        }

        let (amount_a, amount_b) = if current_sqrt_price_x64 < sqrt_price_x64_a {
            let token_a = Self::get_token_amount_a_from_liquidity(
                sqrt_price_x64_a,
                sqrt_price_x64_b,
                liquidity,
            );

            (token_a, 0)
        } else if current_sqrt_price_x64 < sqrt_price_x64_b {
            let token_a = Self::get_token_amount_a_from_liquidity(
                current_sqrt_price_x64,
                sqrt_price_x64_b,
                liquidity,
            );
            let token_b = Self::get_token_amount_b_from_liquidity(
                sqrt_price_x64_a,
                current_sqrt_price_x64,
                liquidity,
            );

            (token_a, token_b)
        } else {
            let token_b = Self::get_token_amount_b_from_liquidity(
                sqrt_price_x64_a,
                sqrt_price_x64_b,
                liquidity,
            );

            (0, token_b)
        };

        (amount_a, amount_b)
    }

    #[inline]
    fn get_token_amount_a_from_liquidity(
        mut sqrt_price_a: u128,
        mut sqrt_price_b: u128,
        liquidity: u128,
    ) -> u64 {
        if sqrt_price_a > sqrt_price_b {
            std::mem::swap(&mut sqrt_price_a, &mut sqrt_price_b)
        }

        let shifted_liq = U256::from(liquidity) << 64;
        let diff = U256::from(sqrt_price_b - sqrt_price_a);

        (((shifted_liq * diff) / sqrt_price_b) / sqrt_price_a).as_u64()
    }

    #[inline]
    fn get_token_amount_b_from_liquidity(
        mut sqrt_price_a: u128,
        mut sqrt_price_b: u128,
        liquidity: u128,
    ) -> u64 {
        if sqrt_price_a > sqrt_price_b {
            std::mem::swap(&mut sqrt_price_a, &mut sqrt_price_b)
        }

        // Shift by 64 to do a faster divide by 2^64
        ((liquidity * (sqrt_price_b - sqrt_price_a)) >> 64) as u64
    }

    #[inline]
    pub fn get_sqrt_price_x64_from_tick(tick: i32) -> u128 {
        let tick_abs = tick.abs();

        let mut ratio: U256 = if tick_abs & 0x1 != 0 {
            U256::from(18445821805675395072u128)
        } else {
            U256::from(u64::MAX) + 1
        };

        if tick_abs & 0x2 != 0 {
            ratio = mul_rsh(ratio, 18444899583751176192u128, 64);
        }
        if tick_abs & 0x4 != 0 {
            ratio = mul_rsh(ratio, 18443055278223355904u128, 64);
        }
        if tick_abs & 0x8 != 0 {
            ratio = mul_rsh(ratio, 18439367220385607680u128, 64);
        }
        if tick_abs & 0x10 != 0 {
            ratio = mul_rsh(ratio, 18431993317065453568u128, 64);
        }
        if tick_abs & 0x20 != 0 {
            ratio = mul_rsh(ratio, 18417254355718170624u128, 64);
        }
        if tick_abs & 0x40 != 0 {
            ratio = mul_rsh(ratio, 18387811781193609216u128, 64);
        }
        if tick_abs & 0x80 != 0 {
            ratio = mul_rsh(ratio, 18329067761203558400u128, 64);
        }
        if tick_abs & 0x100 != 0 {
            ratio = mul_rsh(ratio, 18212142134806163456u128, 64);
        }
        if tick_abs & 0x200 != 0 {
            ratio = mul_rsh(ratio, 17980523815641700352u128, 64);
        }
        if tick_abs & 0x400 != 0 {
            ratio = mul_rsh(ratio, 17526086738831433728u128, 64);
        }
        if tick_abs & 0x800 != 0 {
            ratio = mul_rsh(ratio, 16651378430235570176u128, 64);
        }
        if tick_abs & 0x1000 != 0 {
            ratio = mul_rsh(ratio, 15030750278694412288u128, 64);
        }
        if tick_abs & 0x2000 != 0 {
            ratio = mul_rsh(ratio, 12247334978884435968u128, 64);
        }
        if tick_abs & 0x4000 != 0 {
            ratio = mul_rsh(ratio, 8131365268886854656u128, 64);
        }
        if tick_abs & 0x8000 != 0 {
            ratio = mul_rsh(ratio, 3584323654725218816u128, 64);
        }
        if tick_abs & 0x10000 != 0 {
            ratio = mul_rsh(ratio, 696457651848324352u128, 64);
        }
        if tick_abs & 0x20000 != 0 {
            ratio = mul_rsh(ratio, 26294789957507116u128, 64);
        }
        if tick_abs & 0x40000 != 0 {
            ratio = mul_rsh(ratio, 37481735321082u128, 64);
        }

        if tick > 0 {
            ratio = U256::from(u128::MAX) / ratio;
        }

        ratio.as_u128()
    }
}

#[async_trait]

impl TransactionParserTrait for RaydiumCLMM {
    fn get_name(&self) -> &'static str {
        "RaydiumCLMM"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            RAYDIUM_CLMM_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let grouped_instructions = get_grouped_instructions(txn, |ix| match ix.instruction {
            UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ix)) => {
                if ix.program_id != RAYDIUM_CLMM_PROGRAM_ID {
                    return false;
                }
                let bytes = bs58::decode(&ix.data).into_vec();
                if let Ok(bytes) = bytes {
                    if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
                        return matches!(
                            possible_ix,
                            InstructionUnion::CreatePool(_)
                                | InstructionUnion::OpenPositionV2(_)
                                | InstructionUnion::IncreaseLiquidityV2(_)
                                | InstructionUnion::DecreaseLiquidityV2(_)
                        );
                    }
                }
                false
            }
            _ => false,
        })?;

        for grouped_ix in grouped_instructions {
            let decoded_ix =
                get_partially_decoded_variant(grouped_ix.parent_instruction.instruction)
                    .ok_or_else(|| {
                        error!(
                            "Failed to decode instruction variant for transaction: {}",
                            txn.get_signature()
                        );
                        anyhow!("Failed to decode instruction variant")
                    })?;

            let instruction_data = &decoded_ix.data;
            let instruction_data = bs58::decode(instruction_data).into_vec()?;
            let parsed_ix = InstructionUnion::try_from_slice(&instruction_data)?;

            match parsed_ix {
                InstructionUnion::OpenPositionV2(_) => {
                    let owner = &decoded_ix.accounts[0];
                    let pool_addr = &decoded_ix.accounts[5];
                    let pool_data = txn
                        .get_account_data_after(pool_addr)
                        .map_err(|e| {
                            anyhow!(
                                "Failed to get account data for pool address: {}: {:?}",
                                pool_addr,
                                e
                            )
                        })?
                        .ok_or_else(|| {
                            anyhow!("Missing pool post datum for address: {}", pool_addr)
                        })?;

                    let pool_state = PoolState::try_from_slice(&pool_data[8..])?;

                    let token_mint_a = pool_state.token_mint0;
                    let token_mint_b = pool_state.token_mint1;

                    let token_vault_a = &decoded_ix.accounts[3];
                    let token_vault_b = &decoded_ix.accounts[4];

                    let vault_a_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_a_balance_post = &txn
                        .get_post_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;

                    let change_a = vault_a_balance_post - vault_a_balance_pre;

                    let vault_b_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_b_balance_post = &txn
                        .get_post_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;

                    let change_b = vault_b_balance_post - vault_b_balance_pre;

                    let liq_change = Schema::LiquidityChangeEvent(LiquidityChangeEventSchema {
                        time: txn.get_blocktime_as_naive_datetime()?,
                        owner: owner.parse()?,
                        pool: pool_addr.to_string(),
                        mint: vec![token_mint_a.to_string(), token_mint_b.to_string()],
                        amount: vec![Decimal::from(change_a), Decimal::from(change_b)],
                    });
                    schema.push(liq_change);
                }
                InstructionUnion::CreatePool(_) => {
                    let pool = &decoded_ix.accounts[2];
                    let token_mint_a = &decoded_ix.accounts[3];
                    let token_mint_b = &decoded_ix.accounts[4];
                    let token_vault_a = &decoded_ix.accounts[5];
                    let token_vault_b = &decoded_ix.accounts[6];

                    let lp_info_schema = Schema::LPInfoGState(LPInfoGStateSchema {
                        pool: pool.to_string(),
                        program: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
                        lp_mint: None,
                        underlyings: vec![
                            LPInfoUnderlyingMintVault {
                                mint: token_mint_a.to_string(),
                                vault: token_vault_a.to_string(),
                            },
                            LPInfoUnderlyingMintVault {
                                mint: token_mint_b.to_string(),
                                vault: token_vault_b.to_string(),
                            },
                        ],
                        curve_type: CurveType::ConcentratedLiquidity,
                    });
                    schema.push(lp_info_schema);
                }
                InstructionUnion::IncreaseLiquidityV2(_) => {
                    let owner = &decoded_ix.accounts[0];
                    let pool_addr = &decoded_ix.accounts[2];
                    let pool_data = txn
                        .get_account_data_after(pool_addr)
                        .map_err(|e| {
                            anyhow!(
                                "Failed to get account data for pool address: {}: {:?}",
                                pool_addr,
                                e
                            )
                        })?
                        .ok_or_else(|| {
                            anyhow!("Missing pool post datum for address: {}", pool_addr)
                        })?;
                    let pool_state = PoolState::try_from_slice(&pool_data[8..])?;

                    let token_mint_a = pool_state.token_mint0;
                    let token_mint_b = pool_state.token_mint1;

                    let token_vault_a = &decoded_ix.accounts[9];
                    let token_vault_b = &decoded_ix.accounts[10];

                    let vault_a_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_a_balance_post = &txn
                        .get_post_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let change_a = vault_a_balance_post - vault_a_balance_pre;
                    let vault_b_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_b_balance_post = &txn
                        .get_post_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let change_b = vault_b_balance_post - vault_b_balance_pre;
                    let liq_change = Schema::LiquidityChangeEvent(LiquidityChangeEventSchema {
                        time: txn.get_blocktime_as_naive_datetime()?,
                        owner: owner.parse()?,
                        pool: pool_addr.to_string(),
                        mint: vec![token_mint_a.to_string(), token_mint_b.to_string()],
                        amount: vec![Decimal::from(change_a), Decimal::from(change_b)],
                    });
                    schema.push(liq_change);
                }
                InstructionUnion::DecreaseLiquidityV2(_) => {
                    let owner = &decoded_ix.accounts[0];
                    let pool_addr = &decoded_ix.accounts[3];
                    let pool_data = txn
                        .get_account_data_after(pool_addr)
                        .map_err(|e| {
                            anyhow!(
                                "Failed to get account data for pool address: {}: {:?}",
                                pool_addr,
                                e
                            )
                        })?
                        .ok_or_else(|| {
                            anyhow!("Missing pool post datum for address: {}", pool_addr)
                        })?;
                    let pool_state = PoolState::try_from_slice(&pool_data[8..])?;

                    let token_mint_a = pool_state.token_mint0;
                    let token_mint_b = pool_state.token_mint1;

                    let token_vault_a = &decoded_ix.accounts[5];
                    let token_vault_b = &decoded_ix.accounts[6];

                    let vault_a_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_a_balance_post = &txn
                        .get_post_token_account_balance(token_vault_a)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let change_a = vault_a_balance_pre - vault_a_balance_post;

                    let vault_b_balance_pre = &txn
                        .get_pre_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let vault_b_balance_post = &txn
                        .get_post_token_account_balance(token_vault_b)
                        .unwrap()
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                token_vault_a
                            )
                        })?;
                    let change_b = vault_b_balance_pre - vault_b_balance_post;
                    let liq_change = Schema::LiquidityChangeEvent(LiquidityChangeEventSchema {
                        time: txn.get_blocktime_as_naive_datetime()?,
                        owner: owner.parse()?,
                        pool: pool_addr.to_string(),
                        mint: vec![token_mint_a.to_string(), token_mint_b.to_string()],
                        amount: vec![
                            Decimal::from(change_a) * Decimal::NEGATIVE_ONE,
                            Decimal::from(change_b) * Decimal::NEGATIVE_ONE,
                        ],
                    });
                    schema.push(liq_change);
                }
                _ => {
                    continue;
                }
            };
        }
        Ok(())
    }
}

impl StateSource for RaydiumCLMM {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) {
        let all_acs =
            acct_provider.program_accounts(RAYDIUM_CLMM_PROGRAM_ID.try_into().unwrap(), None);
        for acct in all_acs {
            let data = acct.account.data();
            if data.len() == 1544 {
                let pool = PoolState::try_from_slice(&data[8..]).unwrap();
                let lp_info_schema = Schema::LPInfoGState(LPInfoGStateSchema {
                    pool: acct.pubkey.to_string(),
                    program: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
                    lp_mint: None,
                    underlyings: vec![
                        LPInfoUnderlyingMintVault {
                            mint: pool.token_mint0.to_string(),
                            vault: pool.token_vault0.to_string(),
                        },
                        LPInfoUnderlyingMintVault {
                            mint: pool.token_mint1.to_string(),
                            vault: pool.token_vault1.to_string(),
                        },
                    ],
                    curve_type: CurveType::ConcentratedLiquidity,
                });
                tx.send(lp_info_schema).unwrap();
            }
        }
    }
    fn get_name(&self) -> &'static str {
        "RaydiumCLMM"
    }
}
