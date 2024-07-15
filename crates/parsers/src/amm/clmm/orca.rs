use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use primitive_types::U256;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use std::sync::Arc;
use step_ingestooor_idl_gens::orca_whirlies_gen::{InstructionUnion, Position, Whirlpool};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{Schema, SwapSchema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::{
    get_grouped_instructions, get_total_transfer_amounts_for_pubkey, TransactionLike,
    TransferDirection,
};
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::get_partially_decoded_variant;
use tokio::sync::Mutex;

use super::utils::mul_rsh;

pub struct OrcaWhirlies;

pub const ORCA_WHIRLPOOL_PROGRAM: &str = "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc";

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

#[async_trait]
impl TransactionParserTrait for OrcaWhirlies {
    fn get_name(&self) -> &'static str {
        "Orca Whirlpool Program"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            ORCA_WHIRLPOOL_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let grouped_instructions =
            get_grouped_instructions(decoded_transaction, |ix| match ix.instruction {
                UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ix)) => {
                    if ix.program_id != ORCA_WHIRLPOOL_PROGRAM {
                        return false;
                    }
                    let bytes = bs58::decode(&ix.data).into_vec();
                    if let Ok(bytes) = bytes {
                        if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
                            return matches!(
                                possible_ix,
                                InstructionUnion::Swap(_) | InstructionUnion::TwoHopSwap(_) //call Route from jupyter
                            );
                        }
                    }
                    false
                }
                _ => false,
            })?;

        for grouped_ix in &grouped_instructions {
            let swap_decoded_ix = get_partially_decoded_variant(
                grouped_ix.parent_instruction.instruction,
            )
            .ok_or(anyhow!(
                "Bad predicate for orca swaps. Did not get a PartiallyDecoded variant in tx {}",
                decoded_transaction.get_signature()
            ))?;
            let swap_instruction_data = &swap_decoded_ix.data;
            let swap_instruction_data = bs58::decode(swap_instruction_data).into_vec()?;
            let parsed_swap_ix = InstructionUnion::try_from_slice(&swap_instruction_data)?;

            let swapper: String;

            let in_mint: String;
            let out_mint: String;

            match parsed_swap_ix {
                InstructionUnion::Swap(_) => {
                    let auth = &swap_decoded_ix.accounts[1];
                    swapper = auth.clone();
                    let token_a_mint_account = &swap_decoded_ix.accounts[3]; //in_mint
                    let token_b_mint_account = &swap_decoded_ix.accounts[5];
                    let in_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_a_mint_account)?;
                    let out_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_b_mint_account)?;
                    in_mint = in_ata_data.mint;
                    out_mint = out_ata_data.mint;
                }
                InstructionUnion::TwoHopSwap(_) => {
                    let auth = &swap_decoded_ix.accounts[1];
                    swapper = auth.clone();
                    let token_a_owner_acc = &swap_decoded_ix.accounts[4]; //in_mint
                    let token_b_owner_acc = &swap_decoded_ix.accounts[10];
                    let in_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_a_owner_acc)?;
                    let out_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_b_owner_acc)?;
                    in_mint = in_ata_data.mint;
                    out_mint = out_ata_data.mint;
                }
                _ => {
                    continue;
                }
            };
            let in_amount = get_total_transfer_amounts_for_pubkey(
                decoded_transaction,
                &grouped_ix.involved_instructions,
                &swapper,
                &in_mint,
                &TransferDirection::Send,
            )?
            .into();
            let out_amount = get_total_transfer_amounts_for_pubkey(
                decoded_transaction,
                &grouped_ix.involved_instructions,
                &swapper,
                &out_mint,
                &TransferDirection::Receive,
            )?
            .into();
            let swap_schema = Schema::Swap(SwapSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                program_pubkey: ORCA_WHIRLPOOL_PROGRAM.to_string(),
                swap_auth_pubkey: swapper,
                in_mint_pubkey: in_mint,
                out_mint_pubkey: out_mint,
                in_amount,
                out_amount,
                referring_platform_account_pubkey: None,
                platform_referral_fee: None,
                parent_amm_program_pubkey: None,
                market_pubkey: Some(ORCA_WHIRLPOOL_PROGRAM.to_string()),
            });
            schema.push(swap_schema);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use super::*;
    use rust_decimal::Decimal;
    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };

    #[tokio::test]
    async fn parser_invoke() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/orca/sol_orca_swap_tx.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = OrcaWhirlies;
        parser
            .invoke(&decoded_txn, &mut schema, cache, rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 3);

        let Schema::Swap(route_ix) = &schema[0] else {
            panic!("Expected a swap schema");
        };

        // sol->orca
        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(3303105);
        let expected_out_amount = Decimal::from(300000);

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);

        let Schema::Swap(route_ix) = &schema[1] else {
            panic!("Expected a swap schema");
        };

        // sol->orca
        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(1078140);
        let expected_out_amount = Decimal::from(100000);

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);

        let Schema::Swap(route_ix) = &schema[2] else {
            panic!("Expected a swap schema");
        };

        // sol->bonk
        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263";
        let expected_in_amount = Decimal::from(1097300);
        let expected_out_amount = Decimal::from(633950781);

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
    }
}
