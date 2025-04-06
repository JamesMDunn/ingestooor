use super::utils::mul_rsh;
use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Context, Ok, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use primitive_types::U256;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;

use std::collections::HashMap;
use std::ops::Deref;
use std::sync::mpsc::SyncSender;

use step_ingestooor_idl_gens::raydium_clmm_gen::{
    InstructionUnion, PersonalPositionState, PoolState,
};
use step_ingestooor_sdk::dooot::{
    ClmmGlobalDooot, ClmmUserDooot, CurveType, Dooot, LPInfoDooot, LPInfoUnderlyingMintVault,
    LiquidityChangeEventDooot, SwapEventDooot,
};
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{
    convert_blocktime_to_micros, get_partially_decoded_variant, get_program_id_of_ix,
};

pub struct RaydiumCLMM;

pub const RAYDIUM_CLMM_PROGRAM_ID: &str = "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK";
pub const RAYDIUM_CLMM_PERSONAL_POSITION_DISC: &[u8] =
    &[0x46, 0x6f, 0x96, 0x7e, 0xe6, 0x0f, 0x19, 0x75];
pub const RAYDIUM_CLMM_POOL_STATE_DISC: &[u8] = &[0xf7, 0xed, 0xe3, 0xf5, 0xd7, 0xc3, 0xde, 0x46];
pub const POOL_SEED: &str = "pool";
pub const POSITION_SEED: &str = "position";
// pub const RAYDIUM_CLMM_PROTOCOL_POSITION_DISC: &[u8] =
//     &[0x64, 0xe2, 0x91, 0x63, 0x92, 0xda, 0xa0, 0x6a];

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
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let time = txn.get_block_time();
        let accts = txn
            .iter_accounts()
            .filter(|a| a.datum_changed && a.owner_program == Some(RAYDIUM_CLMM_PROGRAM_ID));

        let ix_tree = txn.get_ix_tree()?;
        let root = ix_tree.root().context("No root in ix tree")?;
        let mut ix_iter = root.traverse_level_order().skip(1);
        // let part_dec = node.data();
        // let Some(part_dec) = part_dec.and_then(get_partially_decoded_variant) else {
        //     continue;
        // };

        // if part_dec.program_id != RAYDIUM_CLMM_PROGRAM_ID {
        //     continue;
        // };

        // let bytes = bs58::decode(&part_dec.data).into_vec()?;
        // let decoded_ix = match InstructionUnion::try_from_slice(&bytes) {
        //     Ok(union) => union,
        //     Err(_) => {
        //         log::warn!(
        //             "Unknown ix variant for Raydium vaults. Bytes: {:?} Sig: {}",
        //             &bytes[..8],
        //             txn.get_signature(),
        //         );
        //         continue;
        //     }
        // };
        for acct in accts {
            let Some(data) = acct.unpack_post_datum()? else {
                log::warn!("RAYDIUM CLMM: Missing post datum(could be closed)");
                continue;
            };
            if data.starts_with(RAYDIUM_CLMM_PERSONAL_POSITION_DISC) {
                let personal_position_state = PersonalPositionState::try_from_slice(&data[8..])?;
                let pool_pda = personal_position_state.pool_id;
                let pool_state_data = &txn
                    .get_account_data_after(&pool_pda.to_string())
                    .map_err(|e| {
                        anyhow!(
                            "Failed to get account data for pool address: {}: {:?}",
                            pool_pda,
                            e
                        )
                    })?
                    .ok_or_else(|| anyhow!("Missing pool post datum for address: {}", pool_pda))?;
                let pool_state = PoolState::try_from_slice(&pool_state_data[8..])?;
                let user_dooot = Dooot::ClmmUser(ClmmUserDooot {
                    time: txn.get_block_time(),
                    pool_pubkey: pool_pda.to_string(),
                    user_pubkey: pool_state.owner.to_string(),
                    position_mint: Some(personal_position_state.nft_mint.to_string()),
                    upper_price: personal_position_state.tick_upper_index.to_string(),
                    lower_price: personal_position_state.tick_lower_index.to_string(),
                    liquidity_shares: personal_position_state.liquidity.to_string(),
                });
                let global_dooot = Dooot::ClmmGlobal(ClmmGlobalDooot {
                    time: txn.get_block_time(),
                    pool_pubkey: pool_pda.to_string(),
                    total_liquidity_shares: Some(pool_state.liquidity.to_string()),
                    current_price: pool_state.sqrt_price_x64.to_string(),
                });
                println!("open_position_v2");
                println!("{:#?}", global_dooot);
                println!("{:#?}", user_dooot);
                dooot.push(user_dooot);
                dooot.push(global_dooot);
            }
            if data.starts_with(RAYDIUM_CLMM_POOL_STATE_DISC) {
                let pool_state = PoolState::try_from_slice(&data[8..])?;
                let lp_info_dooot = Dooot::LPInfo(LPInfoDooot {
                    pool: acct.pubkey.to_string(),
                    program: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
                    lp_mint: None,
                    underlyings: vec![
                        LPInfoUnderlyingMintVault {
                            mint: pool_state.token_mint0.to_string(),
                            vault: pool_state.token_vault0.to_string(),
                        },
                        LPInfoUnderlyingMintVault {
                            mint: pool_state.token_mint1.to_string(),
                            vault: pool_state.token_vault1.to_string(),
                        },
                    ],
                    curve_type: CurveType::ConcentratedLiquidity,
                });
                dooot.push(lp_info_dooot);

                if acct.datum_changed {
                    let vault_a_balance_pre = &txn
                        .get_pre_token_account_balance(&pool_state.token_vault0.to_string())?
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                pool_state.token_vault0
                            )
                        })?;
                    let vault_a_balance_post = &txn
                        .get_post_token_account_balance(&pool_state.token_vault0.to_string())?
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                pool_state.token_vault0
                            )
                        })?;
                    let change_a = *vault_a_balance_post as i128 - *vault_a_balance_pre as i128;
                    let vault_b_balance_pre = &txn
                        .get_pre_token_account_balance(&pool_state.token_vault1.to_string())?
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                pool_state.token_vault1
                            )
                        })?;
                    let vault_b_balance_post = &txn
                        .get_post_token_account_balance(&pool_state.token_vault1.to_string())?
                        .ok_or_else(|| {
                            anyhow!(
                                "Missing post token account balance for address: {}",
                                pool_state.token_vault1
                            )
                        })?;
                    let change_b = *vault_b_balance_post as i128 - *vault_b_balance_pre as i128;
                    let liq_change = Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
                        time: txn.get_block_time(),
                        owner: pool_state.owner.to_string(),
                        pool: acct.pubkey.to_string(),
                        mints: vec![
                            pool_state.token_mint0.to_string(),
                            pool_state.token_mint1.to_string(),
                        ],
                        amounts: vec![Decimal::from(change_a), Decimal::from(change_b)],
                    });
                    dooot.push(liq_change);

                    let (in_mint, out_mint) = if change_a > 0 {
                        (
                            pool_state.token_mint0.to_string(),
                            pool_state.token_mint1.to_string(),
                        )
                    } else if change_b > 0 {
                        (
                            pool_state.token_mint1.to_string(),
                            pool_state.token_mint0.to_string(),
                        )
                    } else {
                        continue;
                    };

                    let auth = pool_state.owner.to_string();

                    let (parent_amm, txfer_amounts) = if let Some(node) = ix_iter.next() {
                        let ixs_scan = node.children().filter_map(|kid| *kid.data());
                        (
                            node.parent()
                                .and_then(|p| *p.data())
                                .and_then(get_program_id_of_ix),
                            txn.get_total_transfer_amounts_for_pubkey_ui_ixs(
                                ixs_scan,
                                &[&auth],
                                &[&in_mint],
                                &[&out_mint],
                            )?,
                        )
                    } else {
                        return Err(anyhow!("cannot find txfer amounts for swap ixs -raydium"));
                    };

                    let in_amount = Decimal::from(txfer_amounts.get_in_amount_u64(&in_mint, &auth));
                    let out_amount =
                        Decimal::from(txfer_amounts.get_out_amount_u64(&out_mint, &auth));

                    let swap_dooot = Dooot::SwapEvent(SwapEventDooot {
                        time: txn.get_block_time(),
                        program_pubkey: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
                        swap_auth_pubkey: auth,
                        in_mint_pubkey: in_mint.clone(),
                        out_mint_pubkey: out_mint.clone(),
                        in_amount,
                        out_amount,
                        referring_platform_account_pubkey: None,
                        platform_referral_fee: None,
                        parent_amm_program_pubkey: parent_amm,
                        market_pubkey: Some(acct.pubkey.to_string()),
                    });
                    dooot.push(swap_dooot);
                };
            }
            // match decoded_ix {
            //     InstructionUnion::CreatePool(_) => {
            //         let pool = &part_dec.accounts[2];
            //         let token_mint_a = &part_dec.accounts[3];
            //         let token_mint_b = &part_dec.accounts[4];
            //         let token_vault_a = &part_dec.accounts[5];
            //         let token_vault_b = &part_dec.accounts[6];

            //         let lp_info_dooot = Dooot::LPInfo(LPInfoDooot {
            //             pool: pool.to_string(),
            //             program: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
            //             lp_mint: None,
            //             underlyings: vec![
            //                 LPInfoUnderlyingMintVault {
            //                     mint: token_mint_a.to_string(),
            //                     vault: token_vault_a.to_string(),
            //                 },
            //                 LPInfoUnderlyingMintVault {
            //                     mint: token_mint_b.to_string(),
            //                     vault: token_vault_b.to_string(),
            //                 },
            //             ],
            //             curve_type: CurveType::ConcentratedLiquidity,
            //         });
            //         dooot.push(lp_info_dooot);
            //     }
            //     InstructionUnion::IncreaseLiquidityV2(_) => {
            //         let owner = &part_dec.accounts[0];
            //         let pool_addr = &part_dec.accounts[2];
            //         let pool_data = txn
            //             .get_account_data_after(pool_addr)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for pool address: {}: {:?}",
            //                     pool_addr,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| {
            //                 anyhow!("Missing pool post datum for address: {}", pool_addr)
            //             })?;
            //         let pool_state = PoolState::try_from_slice(&pool_data[8..])?;

            //         let token_mint_a = pool_state.token_mint0;
            //         let token_mint_b = pool_state.token_mint1;

            //         let token_vault_a = &part_dec.accounts[9];
            //         let token_vault_b = &part_dec.accounts[10];

            //         let vault_a_balance_pre = &txn
            //             .get_pre_token_account_balance(token_vault_a)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let vault_a_balance_post = &txn
            //             .get_post_token_account_balance(token_vault_a)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let change_a = *vault_a_balance_post as i128 - *vault_a_balance_pre as i128;
            //         let vault_b_balance_pre = &txn
            //             .get_pre_token_account_balance(token_vault_b)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let vault_b_balance_post = &txn
            //             .get_post_token_account_balance(token_vault_b)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let change_b = *vault_b_balance_post as i128 - *vault_b_balance_pre as i128;
            //         let liq_change = Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
            //             time: txn.get_block_time(),
            //             owner: owner.parse()?,
            //             pool: pool_addr.to_string(),
            //             mints: vec![token_mint_a.to_string(), token_mint_b.to_string()],
            //             amounts: vec![Decimal::from(change_a), Decimal::from(change_b)],
            //         });
            //         dooot.push(liq_change);
            //     }
            //     InstructionUnion::DecreaseLiquidityV2(_) => {
            //         let owner = &part_dec.accounts[0];
            //         let pool_addr = &part_dec.accounts[3];
            //         let pool_data = txn
            //             .get_account_data_after(pool_addr)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for pool address: {}: {:?}",
            //                     pool_addr,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| {
            //                 anyhow!("Missing pool post datum for address: {}", pool_addr)
            //             })?;
            //         let pool_state = PoolState::try_from_slice(&pool_data[8..])?;

            //         let token_mint_a = pool_state.token_mint0;
            //         let token_mint_b = pool_state.token_mint1;

            //         let token_vault_a = &part_dec.accounts[5];
            //         let token_vault_b = &part_dec.accounts[6];

            //         let vault_a_balance_pre = &txn
            //             .get_pre_token_account_balance(token_vault_a)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let vault_a_balance_post = &txn
            //             .get_post_token_account_balance(token_vault_a)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let change_a = *vault_a_balance_pre as i128 - *vault_a_balance_post as i128;

            //         let vault_b_balance_pre = &txn
            //             .get_pre_token_account_balance(token_vault_b)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let vault_b_balance_post = &txn
            //             .get_post_token_account_balance(token_vault_b)?
            //             .ok_or_else(|| {
            //                 anyhow!(
            //                     "Missing post token account balance for address: {}",
            //                     token_vault_a
            //                 )
            //             })?;
            //         let change_b = *vault_b_balance_pre as i128 - *vault_b_balance_post as i128;
            //         let liq_change = Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
            //             time: txn.get_block_time(),
            //             owner: owner.parse()?,
            //             pool: pool_addr.to_string(),
            //             mints: vec![token_mint_a.to_string(), token_mint_b.to_string()],
            //             amounts: vec![
            //                 Decimal::from(change_a) * Decimal::NEGATIVE_ONE,
            //                 Decimal::from(change_b) * Decimal::NEGATIVE_ONE,
            //             ],
            //         });
            //         dooot.push(liq_change);
            //     }
            //     InstructionUnion::Swap(_) => {
            //         let pool = &part_dec.accounts[2];
            //         let in_mint_acc = &part_dec.accounts[3];
            //         let in_mint = txn.get_token_account_data_by_key(in_mint_acc)?.mint;
            //         let out_mint_acc = &part_dec.accounts[4];
            //         let out_mint = txn.get_token_account_data_by_key(out_mint_acc)?.mint;
            //         let auth = &part_dec.accounts[0];
            //         let parent_amm = node
            //             .parent()
            //             .and_then(|p| *p.data())
            //             .and_then(get_program_id_of_ix);

            //         let txfer_amounts = txn.get_total_transfer_amounts_for_pubkey_ui_ixs(
            //             ixs_scan,
            //             &[auth],
            //             &[&in_mint.to_string()],
            //             &[&out_mint.to_string()],
            //         )?;

            //         let in_amount =
            //             Decimal::from(txfer_amounts.get_in_amount_u64(&in_mint.to_string(), auth));
            //         let out_amount = Decimal::from(
            //             txfer_amounts.get_out_amount_u64(&out_mint.to_string(), auth),
            //         );

            //         let swap_dooot = Dooot::SwapEvent(SwapEventDooot {
            //             time: txn.get_block_time(),
            //             program_pubkey: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
            //             swap_auth_pubkey: auth.to_string(),
            //             in_mint_pubkey: in_mint.to_string(),
            //             out_mint_pubkey: out_mint.to_string(),
            //             in_amount,
            //             out_amount,
            //             referring_platform_account_pubkey: None,
            //             platform_referral_fee: None,
            //             parent_amm_program_pubkey: parent_amm,
            //             market_pubkey: Some(pool.to_string()),
            //         });
            //         dooot.push(swap_dooot);
            //     }
            //     InstructionUnion::SwapV2(_) => {
            //         let pool = &part_dec.accounts[2];
            //         let in_mint = &part_dec.accounts[11];
            //         let out_mint = &part_dec.accounts[12];
            //         let out_token_acc = &part_dec.accounts[4];
            //         let auth_owner = txn
            //             .get_token_account_data_by_key(out_token_acc)?
            //             .owner
            //             .context("Failed to get owner of out token account")?;
            //         let auth = &part_dec.accounts[0];
            //         let parent_amm = node
            //             .parent()
            //             .and_then(|p| *p.data())
            //             .and_then(get_program_id_of_ix);

            //         let txfer_amounts = txn.get_total_transfer_amounts_for_pubkey_ui_ixs(
            //             ixs_scan,
            //             &[&auth_owner, auth],
            //             &[&in_mint.to_string()],
            //             &[&out_mint.to_string()],
            //         )?;

            //         let in_amount =
            //             Decimal::from(txfer_amounts.get_total_in_amount_u64(&in_mint.to_string()));
            //         let out_amount = Decimal::from(
            //             txfer_amounts.get_total_out_amount_u64(&out_mint.to_string()),
            //         );

            //         let swap_v2_dooot = Dooot::SwapEvent(SwapEventDooot {
            //             time: txn.get_block_time(),
            //             program_pubkey: RAYDIUM_CLMM_PROGRAM_ID.to_string(),
            //             swap_auth_pubkey: auth.to_string(),
            //             in_mint_pubkey: in_mint.to_string(),
            //             out_mint_pubkey: out_mint.to_string(),
            //             in_amount,
            //             out_amount,
            //             referring_platform_account_pubkey: None,
            //             platform_referral_fee: None,
            //             parent_amm_program_pubkey: parent_amm,
            //             market_pubkey: Some(pool.to_string()),
            //         });
            //         dooot.push(swap_v2_dooot);
            //     }
            //     InstructionUnion::OpenPositionV2(_) => {
            //         println!("open_position_v2");
            //         let position_nft_mint = &part_dec.accounts[2];
            //         let pool = &part_dec.accounts[5];
            //         let pool_data = txn
            //             .get_account_data_after(pool)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for pool address: {}: {:?}",
            //                     pool,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| anyhow!("Missing pool post datum for address: {}", pool))?;
            //         let pool_state = PoolState::try_from_slice(&pool_data)
            //             .context("Failed to parse pool state")?;
            //         let position = &part_dec.accounts[6];
            //         let position_data = txn
            //             .get_account_data_after(position)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for position address: {}: {:?}",
            //                     position,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| {
            //                 anyhow!("Missing position post datum for address: {}", position)
            //             })?;
            //         let position_state = PersonalPositionState::try_from_slice(&position_data)
            //             .context("Failed to parse position state")?;
            //         let owner = pool_state.owner;
            //         let total_liquidity_changes =
            //             Self::get_token_amounts_from_position(&pool_state, &position_state);

            //         let user_dooot = Dooot::ClmmUser(ClmmUserDooot {
            //             time: txn.get_block_time(),
            //             pool_pubkey: pool.to_string(),
            //             user_pubkey: owner.to_string(),
            //             position_mint: Some(position_nft_mint.to_string()),
            //             upper_price: position_state.tick_upper_index.to_string(),
            //             lower_price: position_state.tick_lower_index.to_string(),
            //             liquidity_shares: position_state.liquidity.to_string(),
            //         });
            //         let global_dooot = Dooot::ClmmGlobal(ClmmGlobalDooot {
            //             time: txn.get_block_time(),
            //             pool_pubkey: pool.to_string(),
            //             total_liquidity_shares: Some(
            //                 total_liquidity_changes.0.to_string()
            //                     + (&total_liquidity_changes.1.to_string()),
            //             ),
            //             current_price: pool_state.sqrt_price_x64.to_string(),
            //         });
            //         println!("open_position_v2");
            //         println!("{:#?}", global_dooot);
            //         println!("{:#?}", user_dooot);
            //         dooot.push(user_dooot);
            //         dooot.push(global_dooot);
            //     }
            //     InstructionUnion::OpenPositionWithToken22Nft(_) => {
            //         let position_nft_mint = &part_dec.accounts[2];
            //         let pool = &part_dec.accounts[4];
            //         let pool_data = txn
            //             .get_account_data_after(pool)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for pool address: {}: {:?}",
            //                     pool,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| anyhow!("Missing pool post datum for address: {}", pool))?;
            //         let pool_state = PoolState::try_from_slice(&pool_data)
            //             .context("Failed to parse pool state")?;
            //         let position = &part_dec.accounts[5];
            //         let position_data = txn
            //             .get_account_data_after(position)
            //             .map_err(|e| {
            //                 anyhow!(
            //                     "Failed to get account data for position address: {}: {:?}",
            //                     position,
            //                     e
            //                 )
            //             })?
            //             .ok_or_else(|| {
            //                 anyhow!("Missing position post datum for address: {}", position)
            //             })?;
            //         let position_state = PersonalPositionState::try_from_slice(&position_data)
            //             .context("Failed to parse position state")?;
            //         let owner = pool_state.owner;
            //         let total_liquidity_changes =
            //             Self::get_token_amounts_from_position(&pool_state, &position_state);

            //         let user_dooot = Dooot::ClmmUser(ClmmUserDooot {
            //             time: txn.get_block_time(),
            //             pool_pubkey: pool.to_string(),
            //             user_pubkey: owner.to_string(),
            //             position_mint: Some(position_nft_mint.to_string()),
            //             upper_price: position_state.tick_upper_index.to_string(),
            //             lower_price: position_state.tick_lower_index.to_string(),
            //             liquidity_shares: total_liquidity_changes.0.to_string()
            //                 + (&total_liquidity_changes.1.to_string()),
            //         });
            //         let global_dooot = Dooot::ClmmGlobal(ClmmGlobalDooot {
            //             time: txn.get_block_time(),
            //             pool_pubkey: pool.to_string(),
            //             total_liquidity_shares: Some(
            //                 total_liquidity_changes.0.to_string()
            //                     + (&total_liquidity_changes.1.to_string()),
            //             ),
            //             current_price: pool_state.sqrt_price_x64.to_string(),
            //         });
            //         println!("open_position_v2");
            //         println!("{:#?}", global_dooot);
            //         println!("{:#?}", user_dooot);
            //         dooot.push(user_dooot);
            //         dooot.push(global_dooot);
            //     }
            //     _ => {
            //         continue;
            //     }
            // };
        }
        Ok(())
    }
}

impl StateSource for RaydiumCLMM {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let mut pools: HashMap<String, PoolState> = HashMap::new();
        let blocktime = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let all_acs = acct_provider.program_accounts(RAYDIUM_CLMM_PROGRAM_ID.try_into()?, None);
        let mut deferred_positions: Vec<(String, Vec<u8>)> = Vec::new();

        for acct in all_acs {
            let data = acct.account.data();
            match data.len() {
                1544 => {
                    let pool = PoolState::try_from_slice(&data[8..])?;

                    let lp_info_dooot = Dooot::LPInfo(LPInfoDooot {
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
                    tx.send(lp_info_dooot)?;

                    let global_dooot = Dooot::ClmmGlobal(ClmmGlobalDooot {
                        time: blocktime,
                        pool_pubkey: acct.pubkey.to_string(),
                        total_liquidity_shares: Some(pool.liquidity.to_string()),
                        current_price: pool.sqrt_price_x64.to_string(),
                    });
                    tx.send(global_dooot)?;
                    pools.insert(acct.pubkey.to_string(), pool);
                }
                281 => {
                    let personal_position = PersonalPositionState::try_from_slice(&data[8..])?;
                    let pool_id = personal_position.pool_id.to_string();

                    if let Some(pool) = pools.get(&pool_id) {
                        let user_dooot = Dooot::ClmmUser(ClmmUserDooot {
                            time: blocktime,
                            pool_pubkey: pool_id.to_string(),
                            user_pubkey: pool.owner.to_string(),
                            position_mint: Some(personal_position.nft_mint.to_string()),
                            upper_price: personal_position.tick_upper_index.to_string(),
                            lower_price: personal_position.tick_lower_index.to_string(),
                            liquidity_shares: personal_position.liquidity.to_string(),
                        });
                        tx.send(user_dooot)?;
                    } else {
                        // for second pass
                        deferred_positions.push((pool_id.to_string(), data[8..].to_vec()));
                    }
                }
                _ => continue,
            }
        }
        println!("deferred number: {:#?}", &deferred_positions.len());

        // deferred positions (if any)
        for (pool_id, raw_data) in deferred_positions {
            if let Some(pool) = pools.get(&pool_id) {
                let personal_position = PersonalPositionState::try_from_slice(&raw_data)?;
                let user_dooot = Dooot::ClmmUser(ClmmUserDooot {
                    time: blocktime,
                    pool_pubkey: pool_id.to_string(),
                    user_pubkey: pool.owner.to_string(),
                    position_mint: Some(personal_position.nft_mint.to_string()),
                    upper_price: personal_position.tick_upper_index.to_string(),
                    lower_price: personal_position.tick_lower_index.to_string(),
                    liquidity_shares: personal_position.liquidity.to_string(),
                });
                tx.send(user_dooot)?;
            }
        }

        Ok(())
    }
    fn get_name(&self) -> &'static str {
        "RaydiumCLMM"
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use step_ingestooor_sdk::structs::simple_mem_cache::SimpleMemCache;

    use super::*;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;

    #[tokio::test]
    async fn invoke_increase_liq() {
        let cache = SimpleMemCache::new(None).await;
        let txn_json = fs::read_to_string("tests/raydium/txn_increase_liquidity_3z7WC7PfXcCLaQP3eLMSLZjd5WmpkGcWVnrK6UDXr7AGgkH36zmaxV5Dp97UFwY4zV8rzAwv8TDZP9pMSiHZFGuv.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = RaydiumCLMM;
        parser
            .invoke(&decoded_txn, &mut schema, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(schema.len(), 1);
        let Dooot::LiquidityChangeEvent(liq_change) = &schema[0] else {
            panic!("Expected a liquidity change dooot");
        };
        let expected_owner = "9cgv1eY5Yj9j8zCYqeot2p6K9WQC7Z3zWt6ogEnfjJno";
        let expected_pool = "3BVNZ9vzUZ9ohoXbvwZXbmkv76vvbZSBSQjNK38YAFJp";
        let expected_mints = vec![
            "So11111111111111111111111111111111111111112",
            "5LafQUrVco6o7KMz42eqVEJ9LW31StPyGjeeu5sKoMtA",
        ];
        let expected_amounts = vec![
            Decimal::from(1701812970u64),
            Decimal::from(3535124014552u64),
        ];
        let actual_owner = &liq_change.owner;
        let actual_pool = &liq_change.pool;
        let actual_mints = &liq_change.mints;
        let actual_amounts = &liq_change.amounts;
        assert_eq!(actual_owner, expected_owner);
        assert_eq!(actual_pool, expected_pool);
        assert_eq!(*actual_mints, *expected_mints);
        assert_eq!(*actual_amounts, *expected_amounts);
    }
    #[tokio::test]
    async fn invoke_decrease_liq() {
        let cache = SimpleMemCache::new(None).await;
        let txn_json = fs::read_to_string("tests/raydium/txn_decrease_liquidity_3oZutjeSzMMUZpJ7YsPC8Dyfjr4JjEcuHABDpZgijbwAHZ7SboEDzDKphv1wwmWfRt4atJDLqmdrg1TTFKodcQ8y.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = RaydiumCLMM;
        parser
            .invoke(&decoded_txn, &mut schema, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(schema.len(), 1);
        let Dooot::LiquidityChangeEvent(liq_change) = &schema[0] else {
            panic!("Expected a liquidity change dooot");
        };

        let expected_owner = "DDsVVof9vHURHutsgJEUkFhTFuJscpt81b5DxKEUt6YS";
        let expected_pool = "E5X7mWprg8pdAqBT5HJ1ehu4crAsgUkUX5MwCjuTusZU";
        let expected_mints = vec![
            "So11111111111111111111111111111111111111112",
            "ZEUS1aR7aX8DFFJf5QjWj2ftDDdNTroMNGo8YoQm3Gq",
        ];
        let expected_amounts = vec![Decimal::from(-3699310752i64), Decimal::from(-4521266i64)];
        let actual_owner = &liq_change.owner;
        let actual_pool = &liq_change.pool;
        let actual_mints = &liq_change.mints;
        let actual_amounts = &liq_change.amounts;
        assert_eq!(actual_owner, expected_owner);
        assert_eq!(actual_pool, expected_pool);
        assert_eq!(*actual_mints, *expected_mints);
        assert_eq!(*actual_amounts, *expected_amounts);
    }
    #[tokio::test]
    async fn invoke_swap() {
        let cache = SimpleMemCache::new(None).await;
        let txn_json = fs::read_to_string("tests/raydium/txn_raydium_swap_nMno3Sw1M9NPvcwCPc7aawnQr1A9DY9heHB1fotbTEWRgToePawcR3NLtdWGJyoCABraBW4dXU6KuJquDxzSZb3.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumCLMM;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        println!("dooots: {:#?}", dooot);
        assert_eq!(dooot.len(), 1);

        let Dooot::SwapEvent(swap_dooot) = &dooot[0] else {
            panic!("Expected a swap dooot");
        };
        let expected_swap_auth_pubkey = "j1oAbxxiDUWvoHxEDhWE7THLjEkDQW2cSHYn2vttxTF";
        let expected_in_mint_pubkey = "So11111111111111111111111111111111111111112";
        let expected_out_mint_pubkey = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
        let expected_in_amount = Decimal::from(84183497u64);
        let expected_out_amount = Decimal::from(12288681u64);
        let expected_parent_amm_program_pubkey =
            Some("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4".to_string());
        let expected_market_pubkey =
            Some("2QdhepnKRTLjjSqPL1PtKNwqrUkoLee5Gqs8bvZhRdMv".to_string());
        let actual_swap_auth_pubkey = &swap_dooot.swap_auth_pubkey;
        let actual_in_mint_pubkey = &swap_dooot.in_mint_pubkey;
        let actual_out_mint_pubkey = &swap_dooot.out_mint_pubkey;
        let actual_in_amount = &swap_dooot.in_amount;
        let actual_out_amount = &swap_dooot.out_amount;
        let actual_parent_amm_program_pubkey = &swap_dooot.parent_amm_program_pubkey;
        let actual_market_pubkey = &swap_dooot.market_pubkey;
        assert_eq!(actual_swap_auth_pubkey, expected_swap_auth_pubkey);
        assert_eq!(actual_in_mint_pubkey, expected_in_mint_pubkey);
        assert_eq!(actual_out_mint_pubkey, expected_out_mint_pubkey);
        assert_eq!(*actual_in_amount, expected_in_amount);
        assert_eq!(*actual_out_amount, expected_out_amount);
        assert_eq!(
            *actual_parent_amm_program_pubkey,
            expected_parent_amm_program_pubkey
        );
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);
    }
    #[tokio::test]
    async fn invoke_swap_v2() {
        let cache = SimpleMemCache::new(None).await;
        let txn_json = fs::read_to_string("tests/raydium/txn_raydium_swap_v2_4nycrrYq3T5QyzBmdBCaR8DhSGTCsqATiRKjdA7x5wBrNV9RZuwbiNnckQTvDp1LHPA9VZRJ9UbtwsrwDG92mTS3.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumCLMM;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        let Dooot::SwapEvent(swap_dooot) = &dooot[0] else {
            panic!("Expected a swap dooot");
        };
        let expected_swap_auth_pubkey = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa";
        let expected_in_mint_pubkey = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
        let expected_out_mint_pubkey = "So11111111111111111111111111111111111111112";
        let expected_in_amount = Decimal::from(744750901u64);
        let expected_out_amount = Decimal::from(5100957214u64);
        let expected_parent_amm_program_pubkey = None;
        let expected_market_pubkey =
            Some("8sLbNZoA1cfnvMJLPfp98ZLAnFSYCFApfJKMbiXNLwxj".to_string());
        let actual_swap_auth_pubkey = &swap_dooot.swap_auth_pubkey;
        let actual_in_mint_pubkey = &swap_dooot.in_mint_pubkey;
        let actual_out_mint_pubkey = &swap_dooot.out_mint_pubkey;
        let actual_in_amount = &swap_dooot.in_amount;
        let actual_out_amount = &swap_dooot.out_amount;
        let actual_parent_amm_program_pubkey = &swap_dooot.parent_amm_program_pubkey;
        let actual_market_pubkey = &swap_dooot.market_pubkey;
        assert_eq!(actual_swap_auth_pubkey, expected_swap_auth_pubkey);
        assert_eq!(actual_in_mint_pubkey, expected_in_mint_pubkey);
        assert_eq!(actual_out_mint_pubkey, expected_out_mint_pubkey);
        assert_eq!(*actual_in_amount, expected_in_amount);
        assert_eq!(*actual_out_amount, expected_out_amount);
        assert_eq!(
            *actual_parent_amm_program_pubkey,
            expected_parent_amm_program_pubkey
        );
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);
    }

    #[tokio::test]
    async fn invoke_swap_v2_zero_amount() {
        let cache = SimpleMemCache::new(None).await;
        let txn_json = fs::read_to_string("tests/raydium/txn_raydium_swap_v2_3btmrMCFSbzkxNe525ZBeFjwLKPNqZFti2ZUYCsRVKZwLJisPKKhEVkyChVLAMTcaNc7nqcQq7a4eW262ZuLeyUD.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumCLMM;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        let Dooot::SwapEvent(swap_dooot) = &dooot[0] else {
            panic!("Expected a swap dooot");
        };
        let expected_swap_auth_pubkey = "J99nkSn8AMnVgeHYR3N8s1tcb9s2g2mw8cNimvq3mu7q";
        let expected_in_mint_pubkey = "2b1kV6DkPAnxd5ixfnxCpjxmKwqjjaYmCZfHsFu24GXo";
        let expected_out_mint_pubkey = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
        let expected_in_amount = Decimal::from(400000000u64);
        let expected_out_amount = Decimal::from(399924384u64);
        let expected_parent_amm_program_pubkey =
            Some("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4".to_string());
        let expected_market_pubkey =
            Some("H6fxtvWLFYSJ66mPJqoz7cg6tk32Pcgc9vXrywu4LEWk".to_string());
        let actual_swap_auth_pubkey = &swap_dooot.swap_auth_pubkey;
        let actual_in_mint_pubkey = &swap_dooot.in_mint_pubkey;
        let actual_out_mint_pubkey = &swap_dooot.out_mint_pubkey;
        let actual_in_amount = &swap_dooot.in_amount;
        let actual_out_amount = &swap_dooot.out_amount;
        let actual_parent_amm_program_pubkey = &swap_dooot.parent_amm_program_pubkey;
        let actual_market_pubkey = &swap_dooot.market_pubkey;
        assert_eq!(actual_swap_auth_pubkey, expected_swap_auth_pubkey);
        assert_eq!(actual_in_mint_pubkey, expected_in_mint_pubkey);
        assert_eq!(actual_out_mint_pubkey, expected_out_mint_pubkey);
        assert_eq!(*actual_in_amount, expected_in_amount);
        assert_eq!(*actual_out_amount, expected_out_amount);
        assert_eq!(
            *actual_parent_amm_program_pubkey,
            expected_parent_amm_program_pubkey
        );
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);
    }
}
