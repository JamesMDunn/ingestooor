use step_ingestooor_idl_gens::meteora_dlmm_gen::{Bin, BinArray, PositionV2};

pub struct MeteoraDLMM;

/// See https://github.com/hubbleprotocol/hubble-common/blob/5409774e24bcf9a0041a5bfa7a4728b015db0730/packages/kamino-sdk/src/utils/meteora.ts#L49
impl MeteoraDLMM {
    pub const MAX_BIN_ARRAY_SIZE: usize = 70;

    #[inline]
    pub fn get_token_holdings_for_position(
        bin_arrays: &[BinArray],
        position: &PositionV2,
    ) -> (u64, u64) {
        let lower_bin_id = position.lower_bin_id as usize;
        let upper_bin_id = position.upper_bin_id as usize;

        let mut total_token_a: u64 = 0;
        let mut total_token_b: u64 = 0;
        for idx in lower_bin_id..=upper_bin_id {
            let bin = Self::get_bin_from_bin_arrays(idx, bin_arrays);
            let Some(bin) = bin else {
                continue;
            };

            let bin_x = bin.amount_x;
            let bin_y = bin.amount_y;
            let bin_liq = bin.liquidity_supply;
            let position_liq = position.liquidity_shares[idx - lower_bin_id];
            let liq_ratio = (position_liq as f64) / (bin_liq as f64);
            let amount_a = (bin_x as f64) * liq_ratio;
            let amount_b = (bin_y as f64) * liq_ratio;
            total_token_a += amount_a as u64;
            total_token_b += amount_b as u64;
        }

        (total_token_a, total_token_b)
    }

    #[inline]
    fn get_bin_array_lower_upper_bin_id(idx: usize) -> (usize, usize) {
        log::warn!("idx: {idx}");
        let lower_id = idx * Self::MAX_BIN_ARRAY_SIZE;
        let upper_id = lower_id + Self::MAX_BIN_ARRAY_SIZE - 1;

        (lower_id, upper_id)
    }

    #[inline]
    fn get_bin_from_bin_array(idx: usize, bin_array: &BinArray) -> Option<&Bin> {
        let (lower_id, _) = Self::get_bin_array_lower_upper_bin_id(bin_array.index as usize);
        let offset = idx.checked_sub(lower_id)?;
        bin_array.bins.get(offset)
    }

    #[inline]
    pub fn get_bin_from_bin_arrays(idx: usize, bin_arrays: &[BinArray]) -> Option<&Bin> {
        bin_arrays
            .iter()
            .find_map(|bin_array| Self::get_bin_from_bin_array(idx, bin_array))
    }
}
