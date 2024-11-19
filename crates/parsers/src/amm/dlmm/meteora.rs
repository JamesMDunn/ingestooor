use std::{collections::HashMap, str::FromStr, sync::Arc};

use anyhow::{anyhow, bail, Result};
use async_trait::async_trait;

use rust_decimal::Decimal;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::meteora_dlmm_gen::{Bin, BinArray, LbPair, PositionV2};
use step_ingestooor_sdk::{
    dooot::{
        CurveType, DLMMPart, DlmmBinArrayDooot, Dooot, LPInfoGStateDooot,
        LPInfoUnderlyingMintVault, LpUserDlmmPositionDooot, VaultBalancesDooot,
    },
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, pod_types::RefFromByteRef, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};
use tokio::sync::Mutex;

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};

pub const METEORA_DLMM_PROGRAM: &str = "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo";
pub const METEORA_DLMM_PROGRAM_PK: Pubkey = Pubkey::new_from_array([
    4, 233, 225, 47, 188, 132, 232, 38, 201, 50, 204, 233, 226, 100, 12, 206, 21, 89, 12, 28, 98,
    115, 176, 146, 87, 8, 186, 59, 133, 32, 176, 188,
]);

/// See https://github.com/hubbleprotocol/hubble-common/blob/5409774e24bcf9a0041a5bfa7a4728b015db0730/packages/kamino-sdk/src/utils/meteora.ts#L49
pub struct MeteoraDLMM;

#[async_trait]
impl TransactionParserTrait for MeteoraDLMM {
    fn get_name(&self) -> &'static str {
        "MeteoraDLMM"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            METEORA_DLMM_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        // let (pools, pos) = txn.get_accounts_typed_2::<LbPair, PositionV2>()?;
        // let pool_lookup = pools
        //     .into_iter()
        //     .map(|p| Ok((Pubkey::from_str(p.pubkey)?, p)))
        //     .collect::<Result<HashMap<_, _>>>()?;

        // let changed_pools = pool_lookup.iter().filter_map(|(key, pool)| {
        //     if pool.post_bytes_exist() {
        //         Some(key)
        //     } else {
        //         None
        //     }
        // });

        // let changed_positions = pos
        //     .into_iter()
        //     .filter(|p| p.is_changed && p.post_bytes_exist());
        let changed_pools = txn
            .iter_accounts()
            .filter(|a| a.datum_changed && a.owner_program == Some(METEORA_DLMM_PROGRAM));

        let time = txn.get_block_time();

        for entry in changed_pools {
            // let entry = pool_lookup
            //     .get(pool_key)
            //     .ok_or_else(|| anyhow!("UNREACHABLE - should find pool in lookup"))?;

            // DEBUG LOGGING SECTION
            let pool_key = entry.pubkey;
            let sig = txn.get_signature();
            let pre_exists = entry.pre_datum.is_some();
            let post_exists = entry.post_datum.is_some();
            let pre_bytes = entry.unpack_pre_datum()?;
            let post_bytes = entry.unpack_post_datum()?;
            let is_changed = entry.datum_changed;
            match (pre_exists, post_exists, pre_bytes, &post_bytes) {
                // Some sanity checks
                (false, _, Some(_), _) => {
                    bail!("Bug in make_typed accts, pre_exists = false, but pre_bytes do exist");
                }
                (true, _, None, _) => {
                    bail!("Bug in make_typed accts, pre_exists = true, but pre_bytes do not exist");
                }
                (_, false, _, Some(_)) => {
                    bail!("Bug in make_typed accts, post_exists = false, but post_bytes do exist");
                }
                (_, true, _, None) => {
                    bail!(
                        "Bug in make_typed accts, post_exists = true, but post_bytes do not exist"
                    );
                }
                // Now look at creations
                (false, true, None, Some(ref post_inner_bytes)) => {
                    let empty_bytes = post_inner_bytes.is_empty();
                    log::warn!("QUELLEN DEBUG - Pool {pool_key} has been initialized to [empty: {empty_bytes}] in {sig}. `pre_exists` is {pre_exists}. `is_changed` is {is_changed}");
                }
                _ => {
                    log::warn!("QUELLEN DEBUG - Got a pool {pool_key} in {sig}. `pre_exists` is {pre_exists}. `post_exists` is {post_exists}. `is_changed` is {is_changed}");
                }
            }
            // END DEBUG LOGGING SECTION

            if !is_changed {
                continue;
            }

            let Some(pool_bytes) = post_bytes else {
                bail!("Post datum not found for MeteoraDLMM!");
            };

            let disc = &pool_bytes[..8];
            let acct_bytes = &pool_bytes[8..];

            if disc == LbPair::DISCRIMINATOR {
                let pool = LbPair::from_bytes(&acct_bytes).map_err(|e| anyhow!(e))?;

                let token_x = pool.token_x_mint.to_string();
                let token_y = pool.token_y_mint.to_string();
                let vault_x = pool.reserve_x.to_string();
                let vault_y = pool.reserve_y.to_string();

                let x_balance = txn.get_post_token_account_balance(&vault_x);
                let y_balance = txn.get_post_token_account_balance(&vault_y);

                if let (Ok(Some(x_balance)), Ok(Some(y_balance))) = (x_balance, y_balance) {
                    let vault_balance_dooot = Dooot::VaultBalances(VaultBalancesDooot {
                        pool_pubkey: pool_key.to_string(),
                        time,
                        vault_balances: vec![Decimal::from(x_balance), Decimal::from(y_balance)],
                    });

                    dooot.push(vault_balance_dooot);
                }

                let info_dooot = Dooot::LPInfoGState(LPInfoGStateDooot {
                    curve_type: CurveType::DynamicLiquidity,
                    lp_mint: None,
                    pool: pool_key.to_string(),
                    program: METEORA_DLMM_PROGRAM.to_string(),
                    underlyings: vec![
                        LPInfoUnderlyingMintVault {
                            mint: token_x.clone(),
                            vault: vault_x.clone(),
                        },
                        LPInfoUnderlyingMintVault {
                            mint: token_y.clone(),
                            vault: vault_y.clone(),
                        },
                    ],
                });

                dooot.push(info_dooot);
            } else if disc == PositionV2::DISCRIMINATOR {
                let pos_data = PositionV2::from_bytes(&acct_bytes).map_err(|e| anyhow!(e))?;
                let user_pubkey = pos_data.owner.to_string();
                let pool_pubkey = pos_data.lb_pair.to_string();

                let (lower_pk, upper_pk) = Self::derive_lower_and_upper_pubkeys(pos_data);

                let lower_post_data = txn.get_account_data_after(&lower_pk.to_string());
                let upper_post_data = txn.get_account_data_after(&upper_pk.to_string());

                if let (Ok(lower_post), Ok(upper_post)) = (lower_post_data, upper_post_data) {
                    let (Some(lower_bin), Some(upper_bin)) = (lower_post, upper_post) else {
                        bail!("Post data not found for MeteoraDLMM!");
                    };

                    let lower_bin =
                        BinArray::from_bytes(&lower_bin[8..]).map_err(|e| anyhow!(e))?;
                    let upper_bin =
                        BinArray::from_bytes(&upper_bin[8..]).map_err(|e| anyhow!(e))?;

                    // make pool parts dooots FIRST, or else sql will insert out of order and possibly break
                    let lower_parts_dooot = Dooot::DlmmBinArray(DlmmBinArrayDooot {
                        time,
                        pool_pubkey: pool_pubkey.clone(),
                        parts_account_pubkey: lower_pk.to_string(),
                        part_index: lower_bin.index as i32,
                        parts: lower_bin.bins.iter().map(Self::bin_to_dlmm_part).collect(),
                    });

                    let upper_parts_dooot = Dooot::DlmmBinArray(DlmmBinArrayDooot {
                        time,
                        pool_pubkey: pool_pubkey.clone(),
                        parts_account_pubkey: upper_pk.to_string(),
                        part_index: upper_bin.index as i32,
                        parts: upper_bin.bins.iter().map(Self::bin_to_dlmm_part).collect(),
                    });

                    dooot.push(lower_parts_dooot);
                    dooot.push(upper_parts_dooot);
                } else {
                    // skip because position can change but bin arrays might not, and won't be in the txn
                    continue;
                };

                // Now create user position dooot to insert
                let dlmm_position_dooot = Dooot::LpUserDlmmPosition(LpUserDlmmPositionDooot {
                    time,
                    lower_part_account_pubkey: lower_pk.to_string(),
                    upper_part_account_pubkey: upper_pk.to_string(),
                    user_pubkey: user_pubkey.clone(),
                    shares: pos_data
                        .liquidity_shares
                        .into_iter()
                        .map(|x| x.to_string())
                        .collect(),
                    position_mint_pubkey: None,
                    fees_claimed: vec![
                        pos_data.total_claimed_fee_x_amount.into(),
                        pos_data.total_claimed_fee_y_amount.into(),
                    ],
                    lower_inner_id: pos_data.lower_bin_id,
                    upper_inner_id: pos_data.upper_bin_id,
                });

                dooot.push(dlmm_position_dooot);
            }
        }

        Ok(())
    }
}

impl StateSource for MeteoraDLMM {
    fn get_name(&self) -> &'static str {
        "MeteoraDLMM"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
    ) -> Result<()> {
        let blocktime = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;

        let accts = acct_provider.program_accounts(METEORA_DLMM_PROGRAM_PK, None);

        let mut pools = vec![];
        let mut bin_arrays = vec![];
        let mut positions = vec![];

        for acct in accts {
            let data = acct.account.data();
            let Some(disc) = data.get(..8) else {
                continue;
            };

            if disc == LbPair::DISCRIMINATOR {
                let data_copy = data[8..].to_vec();
                pools.push((acct.pubkey, data_copy));
            } else if disc == BinArray::DISCRIMINATOR {
                let data_copy = data[8..].to_vec();
                bin_arrays.push((acct.pubkey, data_copy));
            } else if disc == PositionV2::DISCRIMINATOR {
                let data_copy = data[8..].to_vec();
                positions.push(data_copy);
            }
        }

        for (pk, pool) in pools {
            let pool = LbPair::from_bytes(&pool).map_err(|e| anyhow!(e))?;
            let info_dooot = Dooot::LPInfoGState(LPInfoGStateDooot {
                curve_type: CurveType::DynamicLiquidity,
                lp_mint: None,
                pool: pk.to_string(),
                program: METEORA_DLMM_PROGRAM.to_string(),
                underlyings: vec![
                    LPInfoUnderlyingMintVault {
                        mint: pool.token_x_mint.to_string(),
                        vault: pool.reserve_x.to_string(),
                    },
                    LPInfoUnderlyingMintVault {
                        mint: pool.token_y_mint.to_string(),
                        vault: pool.reserve_y.to_string(),
                    },
                ],
            });

            tx.send(info_dooot)?;
        }

        for (pk, bin_array) in bin_arrays.iter() {
            let bin_array = BinArray::from_bytes(bin_array).map_err(|e| anyhow!(e))?;
            let bin_dooot = Dooot::DlmmBinArray(DlmmBinArrayDooot {
                time: blocktime,
                part_index: bin_array.index as i32,
                parts: bin_array.bins.iter().map(Self::bin_to_dlmm_part).collect(),
                parts_account_pubkey: pk.to_string(),
                pool_pubkey: bin_array.lb_pair.to_string(),
            });

            tx.send(bin_dooot)?;
        }

        for position in positions {
            let position = PositionV2::from_bytes(&position).map_err(|e| anyhow!(e))?;

            let (lower_pk, upper_pk) = Self::derive_lower_and_upper_pubkeys(position);

            let dlmm_position_dooot = Dooot::LpUserDlmmPosition(LpUserDlmmPositionDooot {
                time: blocktime,
                lower_part_account_pubkey: lower_pk.to_string(),
                upper_part_account_pubkey: upper_pk.to_string(),
                user_pubkey: position.owner.to_string(),
                shares: position
                    .liquidity_shares
                    .into_iter()
                    .map(|x| x.to_string())
                    .collect(),
                position_mint_pubkey: None,
                fees_claimed: vec![
                    position.total_claimed_fee_x_amount.into(),
                    position.total_claimed_fee_y_amount.into(),
                ],
                lower_inner_id: position.lower_bin_id,
                upper_inner_id: position.upper_bin_id,
            });

            tx.send(dlmm_position_dooot)?;
        }

        Ok(())
    }
}

impl MeteoraDLMM {
    pub const MAX_BIN_ARRAY_SIZE: i64 = 70;
    pub const SCALE_OFFSET: u8 = 64;

    #[inline]
    pub fn bin_to_dlmm_part(bin: &Bin) -> DLMMPart {
        let fee_per_x = bin.fee_amount_x_per_token_stored;
        let fee_per_y = bin.fee_amount_y_per_token_stored;
        let liq = bin.liquidity_supply;
        let liq_sh = liq >> Self::SCALE_OFFSET;
        let fees_x = ((liq_sh * fee_per_x) >> Self::SCALE_OFFSET) as u64;
        let fees_y = ((liq_sh * fee_per_y) >> Self::SCALE_OFFSET) as u64;

        DLMMPart {
            shares: liq.to_string(),
            token_amounts: vec![bin.amount_x.into(), bin.amount_y.into()],
            fee_amounts: vec![fees_x.into(), fees_y.into()],
        }
    }

    #[inline]
    pub fn get_token_holdings_for_position(
        bin_arrays: &[&BinArray],
        position: &PositionV2,
    ) -> (u64, u64) {
        let lower_bin_id = position.lower_bin_id;
        let upper_bin_id = position.upper_bin_id;

        let mut total_token_a: u64 = 0;
        let mut total_token_b: u64 = 0;
        for idx in lower_bin_id..=upper_bin_id {
            let Some(bin) = Self::get_bin_from_bin_arrays(idx, bin_arrays) else {
                continue;
            };

            let bin_x = bin.amount_x;
            let bin_y = bin.amount_y;
            let bin_liq = bin.liquidity_supply;
            let pos_liq_index = idx - lower_bin_id;
            let position_liq = position.liquidity_shares[pos_liq_index as usize];
            let liq_ratio = (position_liq as f64) / (bin_liq as f64);
            let amount_a = (bin_x as f64) * liq_ratio;
            let amount_b = (bin_y as f64) * liq_ratio;
            total_token_a += amount_a as u64;
            total_token_b += amount_b as u64;
        }

        (total_token_a, total_token_b)
    }

    #[inline]
    fn get_bin_array_lower_upper_bin_id(bin_array_index: i64) -> (i64, i64) {
        let lower_id = bin_array_index * Self::MAX_BIN_ARRAY_SIZE;
        let upper_id = lower_id + Self::MAX_BIN_ARRAY_SIZE - 1;

        (lower_id, upper_id)
    }

    #[inline]
    fn get_bin_from_bin_array(bin_idx: i32, bin_array: &BinArray) -> Option<&Bin> {
        let (lower_id, ..) = Self::get_bin_array_lower_upper_bin_id(bin_array.index);
        let offset = bin_idx as i64 - lower_id;
        if offset < 0 {
            return None;
        }

        bin_array.bins.get(offset as usize)
    }

    #[inline]
    pub fn get_bin_from_bin_arrays<'a>(
        bin_idx: i32,
        bin_arrays: &[&'a BinArray],
    ) -> Option<&'a Bin> {
        bin_arrays
            .iter()
            .find_map(|bin_array| Self::get_bin_from_bin_array(bin_idx, bin_array))
    }

    #[inline]
    pub fn bin_id_to_bin_array_index(bin_id: i32) -> i32 {
        let idx = bin_id / (Self::MAX_BIN_ARRAY_SIZE as i32);
        let rem = bin_id % (Self::MAX_BIN_ARRAY_SIZE as i32);

        if bin_id.is_negative() && rem != 0 {
            idx - 1
        } else {
            idx
        }
    }

    #[inline]
    pub fn derive_bin_array_addr(lb_pair: &Pubkey, index: i32, program_id: &Pubkey) -> Pubkey {
        let index_bytes = (index as i64).to_le_bytes();

        Pubkey::find_program_address(
            &["bin_array".as_ref(), lb_pair.as_ref(), &index_bytes],
            program_id,
        )
        .0
    }

    #[inline]
    pub fn derive_lower_and_upper_pubkeys(pos: &PositionV2) -> (Pubkey, Pubkey) {
        let lower_idx = Self::bin_id_to_bin_array_index(pos.lower_bin_id);
        let upper_idx = Self::bin_id_to_bin_array_index(pos.upper_bin_id);

        let lower_pk =
            Self::derive_bin_array_addr(&pos.lb_pair, lower_idx, &METEORA_DLMM_PROGRAM_PK);
        let upper_pk =
            Self::derive_bin_array_addr(&pos.lb_pair, upper_idx, &METEORA_DLMM_PROGRAM_PK);

        (lower_pk, upper_pk)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use solana_sdk::pubkey::Pubkey;

    use super::{MeteoraDLMM, METEORA_DLMM_PROGRAM};

    #[test]
    fn check_math_overflows() {
        let bin_idx1: i64 = -5;
        let bin_idx2: i64 = 5;
        let bin_idx3: i64 = 1283109230119012;
        let bin_idx4: i64 = -1283109230119012;

        let (lower, ..) = MeteoraDLMM::get_bin_array_lower_upper_bin_id(bin_idx1);
        let _calc_offset = bin_idx1 - lower;
        let (lower, ..) = MeteoraDLMM::get_bin_array_lower_upper_bin_id(bin_idx2);
        let _calc_offset = bin_idx2 - lower;
        let (lower, ..) = MeteoraDLMM::get_bin_array_lower_upper_bin_id(bin_idx3);
        let _calc_offset = bin_idx3 - lower;
        let (lower, ..) = MeteoraDLMM::get_bin_array_lower_upper_bin_id(bin_idx4);
        let _calc_offset = bin_idx4 - lower;
    }

    #[test]
    fn deriving_bin_arrays() {
        let lb_pair = Pubkey::from_str("HTvjzsfX3yU6BUodCjZ5vZkUrAxMDTrBs3CJaq43ashR").unwrap();
        let program_id = Pubkey::from_str(METEORA_DLMM_PROGRAM).unwrap();
        let lower_id = -19505;
        let upper_id = -19437;

        let lower_idx = MeteoraDLMM::bin_id_to_bin_array_index(lower_id);
        let upper_idx = MeteoraDLMM::bin_id_to_bin_array_index(upper_id);

        let lower_pubkey =
            MeteoraDLMM::derive_bin_array_addr(&lb_pair, lower_idx, &program_id).to_string();
        let upper_pubkey =
            MeteoraDLMM::derive_bin_array_addr(&lb_pair, upper_idx, &program_id).to_string();

        assert_eq!(lower_pubkey, "A7gbKm6RrhgYqjosSjk2xhL8pRyapSKbKYZc6887jVkj");
        assert_eq!(upper_pubkey, "CPsd3qWfeds4DZ4VUsxebqtgyVi7MPr2BPkPaHBucKGh");
    }
}
