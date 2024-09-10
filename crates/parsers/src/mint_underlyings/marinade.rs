use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use std::sync::Arc;
use step_ingestooor_idl_gens::marinade_finance_gen::State;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{MintUnderlyingSchema, Schema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID};
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::get_parsed_variant;
use tokio::sync::Mutex;

pub struct MarinadeFinance;

pub const MARINADE_MSOL_MINT: &str = "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So";
pub const MARINADE_STATE: &str = "8szGkuLTAux9XMgZ2vtY39jVSowEcpBfFfD8hXSEqdGC";
pub const MARINADE_PROGRAM_ID: &str = "MarBmsSgKXdrN1egZf5sqe1TMai9K1rChYNDJgjq7aD";
pub const SOL_MINT: &str = "So11111111111111111111111111111111111111112";

#[async_trait]
impl TransactionParserTrait for MarinadeFinance {
    fn get_name(&self) -> &'static str {
        "Marinade Finance MSOL Staking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(MARINADE_PROGRAM_ID.to_string()),
            TransactionParserFilter::AccountId(MARINADE_STATE.to_string()),
        ]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        // for ix in decoded_transaction.get_flattened_ixs() {
        // let parsed = get_parsed_variant(ix.instruction);
        // if parsed.is_none() {
        //     continue;
        // }

        // let parsed_ix = parsed.unwrap();

        // if parsed_ix.program_id != TOKEN_PROGRAM_ID
        //     && parsed_ix.program_id != TOKEN_2022_PROGRAM_ID
        // {
        //     continue;
        // }

        // let ix_type = parsed_ix.parsed.get("type").and_then(|v| v.as_str());
        // if ix_type.is_none() {
        //     continue;
        // }

        // let ix_type = ix_type.unwrap();
        // println!("Instruction type: {}", ix_type);

        // Get the account data for both before and after states
        let before = decoded_transaction
            .get_account_data_before(MARINADE_STATE)
            .unwrap()
            .ok_or(anyhow!("No account data before"))?;

        let after = decoded_transaction
            .get_account_data_after(MARINADE_STATE)
            .unwrap()
            .ok_or(anyhow!("No account data after"))?;

        if before.len() != 2616 || after.len() != 2616 {
            return Err(anyhow!("Account data size mismatch: expected 2616 bytes"));
        }

        let mut reader_before = &before[8..]; // Skip the discriminator
        let state_before = match State::deserialize(&mut reader_before) {
            Ok(state) => state,
            Err(e) => {
                println!("Error deserializing state_before: {:?}", e);
                return Err(anyhow!("Error deserializing state_before: {:?}", e));
            }
        };

        let total_cooling_down_before = state_before.stake_system.delayed_unstake_cooling_down
            + state_before.emergency_cooling_down;

        let total_active_balance_before = state_before.validator_system.total_active_balance;
        let reserve_before = state_before.available_reserve_balance;
        let circulating_ticket_balance_before = state_before.circulating_ticket_balance;
        let msol_supply_before = state_before.msol_supply;

        // println!(
        //     "Before state values - Total Active Balance: {}, Reserve: {}, Circulating Ticket Balance: {}",
        //     total_active_balance_before, reserve_before, circulating_ticket_balance_before
        // );

        // Deserialize the after state
        let mut reader_after = &before[8..]; // Skip the discriminator
        let state_after = match State::deserialize(&mut reader_after) {
            Ok(state) => state,
            Err(e) => {
                println!("Error deserializing state_after: {:?}", e);
                return Err(anyhow!("Error deserializing state_after: {:?}", e));
            }
        };

        let total_active_balance_after = state_after.validator_system.total_active_balance;
        let total_cooling_down_after = state_after.stake_system.delayed_unstake_cooling_down
            + state_after.emergency_cooling_down;
        let reserve_after = state_after.available_reserve_balance;
        let circulating_ticket_balance_after = state_after.circulating_ticket_balance;
        let msol_supply_after = state_after.msol_supply;

        // println!(
        //     "After state values - Total Active Balance: {}, Reserve: {}, Circulating Ticket Balance: {}",
        //     total_active_balance_after, reserve_after, circulating_ticket_balance_after
        // );

        // Calculate msol_price before
        let price_per_sol_before =
            (total_active_balance_before + total_cooling_down_before + reserve_before
                - circulating_ticket_balance_before)
                / msol_supply_before;

        // Calculate msol_price after
        let price_per_sol_after =
            (total_active_balance_after + total_cooling_down_after + reserve_after
                - circulating_ticket_balance_after)
                / msol_supply_after;

        let msol_price_before1 = state_before.msol_price;
        println!("MSOL price before: {}", msol_price_before1);
        let msol_price_after1 = state_after.msol_price;
        println!("MSOL price after: {}", msol_price_after1);

        println!("MSOL price before: {}", price_per_sol_before);
        println!("MSOL price after: {}", price_per_sol_after);

        let msol_price_diff = price_per_sol_after - price_per_sol_before;

        if !Decimal::from(msol_price_diff).is_zero() {
            schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
                platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(),
                mints: vec![SOL_MINT.to_string()],
                mints_qty_per_one_parent: vec![price_per_sol_after as f64],
                total_underlying_amounts: vec![Decimal::from(total_active_balance_after)],
            }));
            println!("Schema updated with MintUnderlyings for price change");
        } else {
            println!("No price change detected");
        }
        // }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use env_logger;
    use log::LevelFilter;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn test_marinade_finance() {
        env_logger::builder()
            .filter_level(LevelFilter::Debug)
            .init();
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let txn_json = fs::read_to_string("tests/marinade/marinade_tx_stake_copy_2.json").unwrap();
        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = MarinadeFinance;
        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();
        println!("{:#?}", schema);
    }
}
