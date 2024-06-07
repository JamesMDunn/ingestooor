use primitive_types::U256;
use step_ingestooor_idl_gens::orca_whirlies_gen::{Position, Whirlpool};

use super::utils::mul_rsh;

pub struct OrcaWhirlies;

impl OrcaWhirlies {
    #[inline]
    pub fn get_token_amounts_from_position(pool: &Whirlpool, position: &Position) -> (u64, u64) {
        let lower_sqrt_price_x64 = Self::tick_index_to_sqrt_price_x64(position.tick_lower_index);
        let upper_sqrt_price_x64 = Self::tick_index_to_sqrt_price_x64(position.tick_upper_index);

        let current_sqrt_price_x64 = pool.sqrt_price;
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
        lower_sqrt_price: u128,
        upper_sqrt_price: u128,
        liquidity: u128,
    ) -> (u64, u64) {
        if current_sqrt_price_x64 < lower_sqrt_price {
            let token_a = Self::get_token_amount_a_from_liquidity(
                lower_sqrt_price,
                upper_sqrt_price,
                liquidity,
            );

            (token_a, 0)
        } else if current_sqrt_price_x64 < upper_sqrt_price {
            let token_a = Self::get_token_amount_a_from_liquidity(
                current_sqrt_price_x64,
                upper_sqrt_price,
                liquidity,
            );
            let token_b = Self::get_token_amount_b_from_liquidity(
                lower_sqrt_price,
                current_sqrt_price_x64,
                liquidity,
            );

            (token_a, token_b)
        } else {
            let token_b = Self::get_token_amount_b_from_liquidity(
                lower_sqrt_price,
                upper_sqrt_price,
                liquidity,
            );

            (0, token_b)
        }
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

    /// See https://github.com/orca-so/whirlpools/blob/main/programs/whirlpool/src/math/tick_math.rs#L21
    #[inline]
    fn tick_index_to_sqrt_price_x64(tick: i32) -> u128 {
        if tick > 0 {
            Self::tick_index_to_sqrt_price_positive(tick)
        } else {
            Self::tick_index_to_sqrt_price_negative(tick)
        }
    }

    #[inline]
    fn tick_index_to_sqrt_price_positive(tick: i32) -> u128 {
        let mut ratio: U256 = if tick & 1 != 0 {
            U256::from(79232123823359799118286999567u128)
        } else {
            U256::from(79228162514264337593543950336u128)
        };

        if tick & 2 != 0 {
            ratio = mul_rsh(ratio, 79236085330515764027303304731u128, 96);
        }
        if tick & 4 != 0 {
            ratio = mul_rsh(ratio, 79244008939048815603706035061u128, 96);
        }
        if tick & 8 != 0 {
            ratio = mul_rsh(ratio, 79259858533276714757314932305u128, 96);
        }
        if tick & 16 != 0 {
            ratio = mul_rsh(ratio, 79291567232598584799939703904u128, 96);
        }
        if tick & 32 != 0 {
            ratio = mul_rsh(ratio, 79355022692464371645785046466u128, 96);
        }
        if tick & 64 != 0 {
            ratio = mul_rsh(ratio, 79482085999252804386437311141u128, 96);
        }
        if tick & 128 != 0 {
            ratio = mul_rsh(ratio, 79736823300114093921829183326u128, 96);
        }
        if tick & 256 != 0 {
            ratio = mul_rsh(ratio, 80248749790819932309965073892u128, 96);
        }
        if tick & 512 != 0 {
            ratio = mul_rsh(ratio, 81282483887344747381513967011u128, 96);
        }
        if tick & 1024 != 0 {
            ratio = mul_rsh(ratio, 83390072131320151908154831281u128, 96);
        }
        if tick & 2048 != 0 {
            ratio = mul_rsh(ratio, 87770609709833776024991924138u128, 96);
        }
        if tick & 4096 != 0 {
            ratio = mul_rsh(ratio, 97234110755111693312479820773u128, 96);
        }
        if tick & 8192 != 0 {
            ratio = mul_rsh(ratio, 119332217159966728226237229890u128, 96);
        }
        if tick & 16384 != 0 {
            ratio = mul_rsh(ratio, 179736315981702064433883588727u128, 96);
        }
        if tick & 32768 != 0 {
            ratio = mul_rsh(ratio, 407748233172238350107850275304u128, 96);
        }
        if tick & 65536 != 0 {
            ratio = mul_rsh(ratio, 2098478828474011932436660412517u128, 96);
        }
        if tick & 131072 != 0 {
            ratio = mul_rsh(ratio, 55581415166113811149459800483533u128, 96);
        }
        if tick & 262144 != 0 {
            ratio = mul_rsh(ratio, 38992368544603139932233054999993551u128, 96);
        }

        (ratio >> 32).as_u128()
    }

    #[inline]
    fn tick_index_to_sqrt_price_negative(tick: i32) -> u128 {
        let abs_tick = tick.abs();

        let mut ratio: u128 = if abs_tick & 1 != 0 {
            18445821805675392311
        } else {
            18446744073709551616
        };

        if abs_tick & 2 != 0 {
            ratio = (ratio * 18444899583751176498) >> 64
        }
        if abs_tick & 4 != 0 {
            ratio = (ratio * 18443055278223354162) >> 64
        }
        if abs_tick & 8 != 0 {
            ratio = (ratio * 18439367220385604838) >> 64
        }
        if abs_tick & 16 != 0 {
            ratio = (ratio * 18431993317065449817) >> 64
        }
        if abs_tick & 32 != 0 {
            ratio = (ratio * 18417254355718160513) >> 64
        }
        if abs_tick & 64 != 0 {
            ratio = (ratio * 18387811781193591352) >> 64
        }
        if abs_tick & 128 != 0 {
            ratio = (ratio * 18329067761203520168) >> 64
        }
        if abs_tick & 256 != 0 {
            ratio = (ratio * 18212142134806087854) >> 64
        }
        if abs_tick & 512 != 0 {
            ratio = (ratio * 17980523815641551639) >> 64
        }
        if abs_tick & 1024 != 0 {
            ratio = (ratio * 17526086738831147013) >> 64
        }
        if abs_tick & 2048 != 0 {
            ratio = (ratio * 16651378430235024244) >> 64
        }
        if abs_tick & 4096 != 0 {
            ratio = (ratio * 15030750278693429944) >> 64
        }
        if abs_tick & 8192 != 0 {
            ratio = (ratio * 12247334978882834399) >> 64
        }
        if abs_tick & 16384 != 0 {
            ratio = (ratio * 8131365268884726200) >> 64
        }
        if abs_tick & 32768 != 0 {
            ratio = (ratio * 3584323654723342297) >> 64
        }
        if abs_tick & 65536 != 0 {
            ratio = (ratio * 696457651847595233) >> 64
        }
        if abs_tick & 131072 != 0 {
            ratio = (ratio * 26294789957452057) >> 64
        }
        if abs_tick & 262144 != 0 {
            ratio = (ratio * 37481735321082) >> 64
        }

        ratio
    }
}
