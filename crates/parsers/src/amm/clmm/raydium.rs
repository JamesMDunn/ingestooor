use primitive_types::U256;
use step_ingestooor_idl_gens::raydium_clmm_gen::{PersonalPositionState, PoolState};

use super::utils::mul_rsh;

pub struct RaydiumCLMM;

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
