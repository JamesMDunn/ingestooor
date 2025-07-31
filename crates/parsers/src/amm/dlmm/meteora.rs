use std::collections::HashMap;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use zstd::zstd_safe::WriteBuf;

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::meteora_dlmm_gen::meteora_dlmm::{
    accounts::{BinArray, LbPair, PositionV2},
    types::Bin,
};
use step_ingestooor_sdk::{
    dooot::{
        CurveType, DLMMPart, DlmmGlobalDooot, DlmmUserDooot, Dooot, LPInfoDooot,
        LPInfoUnderlyingMintVault,
    },
    trait_defs::{
        cache::TimeSeriesCacheLike, discriminatable::Discriminatable, pod_types::RefFromByteRef,
        transaction::TransactionLike,
    },
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub const METEORA_DLMM_PROGRAM: &str = "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo";
pub const METEORA_DLMM_PROGRAM_PK: Pubkey = Pubkey::new_from_array([
    4, 233, 225, 47, 188, 132, 232, 38, 201, 50, 204, 233, 226, 100, 12, 206, 21, 89, 12, 28, 98,
    115, 176, 146, 87, 8, 186, 59, 133, 32, 176, 188,
]);

// // Implement RefFromByteRef for Meteora types that used to be bytemuck::Pod
// impl RefFromByteRef for LbPair {
//     fn from_bytes<'a>(bytes: &'a [u8]) -> Result<MaybeRef<'a, Self>> {
//         if bytes.len() < size_of::<Self>() {
//             return Err(anyhow!("Not enough bytes for LbPair"));
//         }
//         let lb_pair = BorshDeserialize::deserialize(&mut &bytes[..])?
//             .map_err(|e| anyhow!("Failed to deserialize LbPair: {}", e))?;
//         Ok(MaybeRef::new(lb_pair))
//     }
// }

// impl RefFromByteRef for BinArray {
//     fn from_bytes<'a>(bytes: &'a [u8]) -> Result<MaybeRef<'a, Self>> {
//         if bytes.len() < size_of::<Self>() {
//             return Err(anyhow!("Not enough bytes for BinArray"));
//         }
//         let bin_array = BorshDeserialize::deserialize(&mut &bytes[..])?
//             .map_err(|e| anyhow!("Failed to deserialize BinArray: {}", e))?;
//         Ok(MaybeRef::new(bin_array))
//     }
// }

// impl RefFromByteRef for PositionV2 {
//     fn from_bytes<'a>(bytes: &'a [u8]) -> Result<MaybeRef<'a, Self>> {
//         if bytes.len() < size_of::<Self>() {
//             return Err(anyhow!("Not enough bytes for PositionV2"));
//         }
//         let position = BorshDeserialize::deserialize(&mut &bytes[..])?
//             .map_err(|e| anyhow!("Failed to deserialize PositionV2: {}", e))?;
//         Ok(MaybeRef::new(position))
//     }
// }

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
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let mut pool_lookup = HashMap::new();
        let mut positions = HashMap::new();
        let mut bin_arrays = HashMap::new();

        for account in txn.iter_accounts() {
            // Skip accounts without post data
            let Some(account_data) = account.post_datum.as_ref() else {
                continue;
            };

            if account_data.len() < 8 {
                continue;
            }

            let discriminator = &account_data[0..8];

            if discriminator.as_bytes() == LbPair::discriminator().1.as_slice() {
                if let Ok(pool) =
                    <LbPair as RefFromByteRef>::from_bytes(account_data[8..].as_bytes())
                {
                    if account.datum_changed {
                        pool_lookup.insert(account.pubkey, (account.clone(), pool));
                    }
                }
            } else if discriminator.as_bytes() == PositionV2::discriminator().1.as_slice() {
                if let Ok(position) =
                    <PositionV2 as RefFromByteRef>::from_bytes(account_data[8..].as_bytes())
                {
                    if account.datum_changed {
                        positions.insert(account.pubkey, (account.clone(), position));
                    }
                }
            } else if discriminator.as_bytes() == BinArray::discriminator().1.as_slice() {
                if let Ok(bin_array) =
                    <BinArray as RefFromByteRef>::from_bytes(account_data[8..].as_bytes())
                {
                    if account.datum_changed {
                        bin_arrays.insert(account.pubkey, (account.clone(), bin_array));
                    }
                }
            }
        }

        let time = txn.get_block_time();

        for pool_key in pool_lookup.keys() {
            let entry = pool_lookup
                .get(pool_key)
                .ok_or_else(|| anyhow!("UNREACHABLE - should find pool in lookup"))?;
            let pool = &entry.1;

            let token_x = pool.token_x_mint.to_string();
            let token_y = pool.token_y_mint.to_string();
            let vault_x = pool.reserve_x.to_string();
            let vault_y = pool.reserve_y.to_string();

            if entry.0.was_created {
                let info_dooot = Dooot::LPInfo(LPInfoDooot {
                    time,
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
            }
        }

        for (key, (account, _bin_array_ref)) in bin_arrays {
            // Parse bin array from account data
            let post_data = account
                .post_datum
                .as_ref()
                .ok_or_else(|| anyhow!("Missing post data for bin array account {}", key))?;
            let bin_array = bytemuck::try_from_bytes::<BinArray>(post_data.as_bytes())
                .map_err(|e| anyhow!("Failed to parse bin array for {}: {}", key, e))?;
            let parsed_parts = bin_array.bins.iter().map(Self::bin_to_dlmm_part).collect();

            let parts_dooot = Dooot::DlmmGlobal(DlmmGlobalDooot {
                time,
                pool_pubkey: bin_array.lb_pair.to_string(),
                parts_account_pubkey: key.to_string(),
                part_index: bin_array.index as i32,
                parts: parsed_parts,
            });

            dooot.push(parts_dooot);
        }

        for (_key, (account, _position_ref)) in positions {
            // We need to get the position data from account.post_datum
            let post_data = account
                .post_datum
                .as_ref()
                .ok_or_else(|| anyhow!("Missing post data for position account {}", _key))?;
            let pos_data = bytemuck::try_from_bytes::<PositionV2>(post_data.as_bytes())
                .map_err(|e| anyhow!("Failed to parse position for {}: {}", _key, e))?;

            let user_pubkey = pos_data.owner.to_string();

            let (lower_pk, upper_pk) = Self::derive_lower_and_upper_pubkeys(pos_data);

            // Now create user position dooot to insert
            let dlmm_position_dooot = Dooot::DlmmUser(DlmmUserDooot {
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
                // `Lower` binarray is user's "primary", so we'll put fees here
                fees_claimed: vec![
                    pos_data.total_claimed_fee_x_amount.into(),
                    pos_data.total_claimed_fee_y_amount.into(),
                ],
                lower_inner_id: pos_data.lower_bin_id,
                upper_inner_id: pos_data.upper_bin_id,
            });

            dooot.push(dlmm_position_dooot);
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
        _ts_cache: &impl TimeSeriesCacheLike,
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

            if disc == LbPair::discriminator().1 {
                let data_copy = data[8..].to_vec();
                pools.push((acct.pubkey, data_copy));
            } else if disc == BinArray::discriminator().1 {
                let data_copy = data[8..].to_vec();
                bin_arrays.push((acct.pubkey, data_copy));
            } else if disc == PositionV2::discriminator().1 {
                let data_copy = data[8..].to_vec();
                positions.push(data_copy);
            }
        }

        for (pk, pool) in pools {
            let pool = LbPair::from_bytes(&pool).map_err(|e| anyhow!(e))?;
            let info_dooot = Dooot::LPInfo(LPInfoDooot {
                time: blocktime,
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
            let bin_dooot = Dooot::DlmmGlobal(DlmmGlobalDooot {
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

            let (lower_pk, upper_pk) = Self::derive_lower_and_upper_pubkeys(&position);

            let dlmm_position_dooot = Dooot::DlmmUser(DlmmUserDooot {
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
        let price = bin.price;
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
            price: price.to_string(),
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
    use std::fs;
    use std::str::FromStr;

    use super::{MeteoraDLMM, METEORA_DLMM_PROGRAM};
    use crate::TransactionParserTrait;
    use solana_sdk::pubkey::Pubkey;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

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

    #[tokio::test]
    async fn failing_dlq() {
        let file = fs::read_to_string("./tests/meteora_amm/meteora_failing.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = MeteoraDLMM {};
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooots = vec![];

        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();
    }
}
