use step_ingestooor_idl_gens::meteora_dlmm_gen::{Bin, BinArray, PositionV2};

pub struct MeteoraDLMM;

/// See https://github.com/hubbleprotocol/hubble-common/blob/5409774e24bcf9a0041a5bfa7a4728b015db0730/packages/kamino-sdk/src/utils/meteora.ts#L49
impl MeteoraDLMM {
    pub const MAX_BIN_ARRAY_SIZE: i64 = 70;

    #[inline]
    pub fn get_token_holdings_for_position(
        bin_arrays: &[BinArray],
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
    pub fn get_bin_from_bin_arrays(bin_idx: i32, bin_arrays: &[BinArray]) -> Option<&Bin> {
        bin_arrays
            .iter()
            .find_map(|bin_array| Self::get_bin_from_bin_array(bin_idx, bin_array))
    }
}

#[cfg(test)]
mod tests {
    use super::MeteoraDLMM;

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
}
