use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use log::{debug, error, info};
use primitive_types::U256;
use rust_decimal::Decimal;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use std::sync::Arc;
use step_ingestooor_idl_gens::orca_whirlies_gen::{InstructionUnion, Position, Whirlpool};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{Schema, SwapSchema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::{get_grouped_instructions, TransactionLike};
use step_ingestooor_sdk::utils::spl_ixs::SPLParsedInstruction;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{get_parsed_variant, get_partially_decoded_variant};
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
                                InstructionUnion::Swap(_) | InstructionUnion::TwoHopSwap(_)
                            );
                        }
                    }
                    false
                }
                _ => false,
            })?;

        let mut swap_vector: Vec<(
            (String, String, String, Option<String>, Option<String>),
            (u64, u64),
        )> = Vec::new(); // ((in_mint, out_mint, swapper, parent_amm, market_pubkey), (in_amount, out_amount))
        let mut swapper: String;

        for grouped_ix in &grouped_instructions {
            let inner = &grouped_ix.involved_instructions;
            let swap_decoded_ix =
                get_partially_decoded_variant(grouped_ix.parent_instruction.instruction)
                    .ok_or_else(|| {
                        error!(
                            "Failed to decode instruction variant for transaction: {}",
                            decoded_transaction.get_signature()
                        );
                        anyhow!("Failed to decode instruction variant")
                    })?;
            let swap_instruction_data = &swap_decoded_ix.data;
            let swap_instruction_data = bs58::decode(swap_instruction_data).into_vec()?;
            let parsed_swap_ix = InstructionUnion::try_from_slice(&swap_instruction_data)?;

            match parsed_swap_ix {
                InstructionUnion::Swap(_) => {
                    info!("Executing swap");
                    let auth = &swap_decoded_ix.accounts[1];
                    swapper = auth.clone();

                    for i in (0..inner.len()).step_by(2) {
                        let tx_in = get_parsed_variant(inner[i].instruction)
                            .ok_or(anyhow!("Error on getting inner instructions"))?;
                        let SPLParsedInstruction::TokenTransfer(t_in) =
                            serde_json::from_value(tx_in.parsed.clone())?
                        else {
                            return Err(anyhow!("Failed to parse in instruction"));
                        };

                        let tx_out = get_parsed_variant(inner[i + 1].instruction)
                            .ok_or(anyhow!("Error on getting inner instructions"))?;
                        let SPLParsedInstruction::TokenTransfer(t_out) =
                            serde_json::from_value(tx_out.parsed.clone())?
                        else {
                            return Err(anyhow!("Failed to parse out instruction"));
                        };

                        let in_mint = decoded_transaction
                            .get_token_account_data_by_key(&t_in.info.source)?
                            .mint;
                        let in_amount = t_in.info.amount;
                        let out_mint = decoded_transaction
                            .get_token_account_data_by_key(&t_out.info.destination)?
                            .mint;
                        let out_amount = t_out.info.amount;
                        let market_pubkey = t_out.info.authority;
                        let mut parent_amm = None;
                        for parent in inner {
                            parent_amm = parent.get_ix_parent_program_id(decoded_transaction);
                        }
                        swap_vector.push((
                            (
                                in_mint,
                                out_mint,
                                swapper.clone(),
                                Some(parent_amm.unwrap().clone()),
                                Some(market_pubkey),
                            ),
                            (in_amount, out_amount),
                        ));
                        info!("Inserted new entry successfully in Swap")
                    }
                }
                InstructionUnion::TwoHopSwap(_) => {
                    info!("Executing two-hop swap");
                    let auth = &swap_decoded_ix.accounts[1];
                    swapper = auth.clone();

                    for i in (0..inner.len()).step_by(2) {
                        let tx_in = get_parsed_variant(inner[i].instruction)
                            .ok_or(anyhow!("Error on getting inner instructions"))?;
                        let SPLParsedInstruction::TokenTransfer(t_in) =
                            serde_json::from_value(tx_in.parsed.clone())?
                        else {
                            return Err(anyhow!("Failed to parse in instruction"));
                        };

                        let tx_out = get_parsed_variant(inner[i + 1].instruction)
                            .ok_or(anyhow!("Error on getting inner instructions"))?;
                        let SPLParsedInstruction::TokenTransfer(t_out) =
                            serde_json::from_value(tx_out.parsed.clone())?
                        else {
                            return Err(anyhow!("Failed to parse out instruction"));
                        };

                        let in_mint = decoded_transaction
                            .get_token_account_data_by_key(&t_in.info.source)?
                            .mint;
                        let in_amount = t_in.info.amount;
                        let out_mint = decoded_transaction
                            .get_token_account_data_by_key(&t_out.info.destination)?
                            .mint;
                        let out_amount = t_out.info.amount;
                        let parent_amm = ORCA_WHIRLPOOL_PROGRAM.to_string();
                        let market_pubkey = t_out.info.authority;

                        let new_entry = (
                            (
                                in_mint.clone(),
                                out_mint.clone(),
                                swapper.clone(),
                                Some(parent_amm),
                                Some(market_pubkey),
                            ),
                            (in_amount, out_amount),
                        );

                        let exists = swap_vector
                            .iter()
                            .any(|(key, value)| key == &new_entry.0 && value == &new_entry.1);

                        if !exists {
                            debug!(
                                "Inserting new entry: {:?} with values {:?}",
                                new_entry.0, new_entry.1
                            );
                            swap_vector.push(new_entry);
                            debug!("Inserted new entry successfully");
                        } else {
                            debug!(
                                "Entry with key {:?} and values {:?} already exists, not inserting",
                                new_entry.0, new_entry.1
                            );
                        }
                    }
                    let mut to_insert = Vec::new();
                    for ((in_mint, out_mint, swapper, _, _), (in_amount, _)) in &swap_vector {
                        for ((in_mint_other, out_mint_other, _, _, _), (_, out_amount_other)) in
                            &swap_vector
                        {
                            if out_mint == in_mint_other {
                                debug!(
                                    "Found matching mints: {} (out) == {} (in)",
                                    out_mint, in_mint_other
                                );
                                let mut parent_amm = None;
                                for parent in inner {
                                    parent_amm =
                                        parent.get_ix_parent_program_id(decoded_transaction);
                                }
                                let new_key = (
                                    in_mint.clone(),
                                    out_mint_other.clone(),
                                    swapper.clone(),
                                    Some(parent_amm.unwrap().to_string()),
                                    None,
                                );
                                let new_values = (*in_amount, *out_amount_other);
                                to_insert.push((new_key.clone(), new_values));
                                debug!(
                                    "Prepared to insert merged entry: {:?} with values {:?}",
                                    new_key, new_values
                                );
                            }
                        }
                    }

                    for (new_key, new_values) in to_insert {
                        debug!(
                            "Inserting merged entry: {:?} with values {:?}",
                            new_key, new_values
                        );
                        if !swap_vector
                            .iter()
                            .any(|(key, value)| key == &new_key && value == &new_values)
                        {
                            swap_vector.push((new_key.clone(), new_values));
                            debug!("Inserted merged entry: {:?} successfully", new_key);
                        } else {
                            debug!(
                                "Entry with key {:?} and values {:?} already exists, not inserting",
                                new_key, new_values
                            );
                        }
                    }
                }
                _ => {
                    continue;
                }
            };
        }
        for ((in_mint, out_mint, swapper, parent_amm, market_pubkey), (in_amount, out_amount)) in
            &swap_vector
        {
            let swap_schema = Schema::Swap(SwapSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                program_pubkey: ORCA_WHIRLPOOL_PROGRAM.to_string(),
                swap_auth_pubkey: swapper.clone(),
                in_mint_pubkey: in_mint.clone(),
                out_mint_pubkey: out_mint.clone(),
                in_amount: Decimal::from(*in_amount),
                out_amount: Decimal::from(*out_amount),
                referring_platform_account_pubkey: None,
                platform_referral_fee: None,
                parent_amm_program_pubkey: parent_amm.clone(),
                market_pubkey: market_pubkey.clone(),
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

    // use env_logger::builder;
    // use log::LevelFilter;
    // use once_cell::sync::Lazy;
    // use std::sync::Once;
    //
    // static INIT: Once = Once::new();
    //
    // static TEST_SETUP: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
    //
    // pub fn setup() {
    //     let _guard = TEST_SETUP.lock();
    // }
    //
    // fn setup_logging() {
    //     let _ = env_logger::builder()
    //         .filter_level(log::LevelFilter::Debug)
    //         .is_test(true)
    //         .try_init();
    // }
    //
    // pub fn initialize() {
    //     INIT.call_once(|| {
    //         builder()
    //             .is_test(true)
    //             .filter_level(LevelFilter::Trace)
    //             .init();
    //     });
    // }

    #[tokio::test]
    async fn parser_invoke() {
        // initialize();
        // setup();
        // setup_logging();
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

        // println!("{:#?}", schema);
        assert_eq!(schema.len(), 7);

        let Schema::Swap(route_ix) = &schema[0] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(3303105);
        let expected_out_amount = Decimal::from(300000);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = Some(
            "Hxw77h9fEx598afiiZunwHaX3vYu9UskDk9EpPNZp1mG"
                .parse()
                .unwrap(),
        );

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[1] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "octo82drBEdm8CSDaEKBymVn86TBtgmPnDdmE64PTqJ";
        let expected_in_amount = Decimal::from(1078140);
        let expected_out_amount = Decimal::from(5593220329i64);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = Some(
            "Df7vWhJQXNvtQACxiDBFYba8ogaAi7oqTGvsW7jYphHD"
                .parse()
                .unwrap(),
        );

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[2] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "octo82drBEdm8CSDaEKBymVn86TBtgmPnDdmE64PTqJ";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(5593220329i64);
        let expected_out_amount = Decimal::from(100000);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = Some(
            "3t5fcfQ7cLRe1Cydoy19miMWcLaF335V2FVEKTErom5N"
                .parse()
                .unwrap(),
        );

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[3] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(1078140);
        let expected_out_amount = Decimal::from(100000);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = None;

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[4] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263";
        let expected_in_amount = Decimal::from(1097300);
        let expected_out_amount = Decimal::from(633950781);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = Some(
            "3ne4mWqdYuNiYrYZC9TrA3FcfuFdErghH97vNPbjicr1"
                .parse()
                .unwrap(),
        );

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[5] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(633950781);
        let expected_out_amount = Decimal::from(100000);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = Some(
            "6u3MNQnnaRsc3rJ4fiKsQ2SZZZmNenhEigJDGRFUTQYS"
                .parse()
                .unwrap(),
        );

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(
            actual_in_mint, expected_in_mint,
            "Mints do not match as expected."
        );
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);

        let Schema::Swap(route_ix) = &schema[6] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(1097300);
        let expected_out_amount = Decimal::from(100000);
        let expected_parent_amm: Option<String> = Some(
            "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey: Option<String> = None;

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;
        let actual_swapper = &route_ix.swap_auth_pubkey;
        let actual_parent_amm = &route_ix.parent_amm_program_pubkey;
        let actual_market_pubkey = &route_ix.market_pubkey;

        assert_eq!(actual_swapper, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
        assert_eq!(*actual_parent_amm, expected_parent_amm);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);
    }
}
