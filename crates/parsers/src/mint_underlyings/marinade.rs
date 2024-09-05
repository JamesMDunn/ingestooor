use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use log::info;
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
        for ix in decoded_transaction.get_flattened_ixs() {
            let parsed = get_parsed_variant(ix.instruction);
            if parsed.is_none() {
                // println!("Skipping instruction without parsed variant");
                continue;
            }

            let parsed_ix = parsed.unwrap();
            // println!("Parsed instruction: {:?}", parsed_ix);

            if parsed_ix.program_id != TOKEN_PROGRAM_ID
                && parsed_ix.program_id != TOKEN_2022_PROGRAM_ID
            {
                // println!("Skipping non-token program instruction");
                continue;
            }

            let ix_type = parsed_ix.parsed.get("type").and_then(|v| v.as_str());
            if ix_type.is_none() {
                // println!("No instruction type found, skipping");
                continue;
            }

            let ix_type = ix_type.unwrap();
            println!("Instruction type: {}", ix_type);

            match ix_type {
                "burn" | "transfer" | "merge" | "mintTo" | "initializeAccount3"
                | "closeAccount" => {
                    println!("Found relevant instruction type: {}", ix_type);
                    let before = decoded_transaction
                        .get_account_data_before(MARINADE_STATE)
                        .unwrap()
                        .ok_or(anyhow!("No account data before"))?;
                    
                    let data_before = State::try_from_slice(&before[8..]).unwrap();
                    println!("Before: {:?}", data_before.available_reserve_balance);

                    let after = decoded_transaction
                        .get_account_data_after(MARINADE_STATE)
                        .unwrap()
                        .ok_or(anyhow!("No account data after"))?;
                    let data_after = State::try_from_slice(&after[8..]).unwrap();
                    println!("After: {:?}", data_after.available_reserve_balance);
                }
                _ => continue,
            }
        }
        // let diff = 0;
        // if diff > 0 {
        //     schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
        //         time: decoded_transaction.get_blocktime_as_naive_datetime()?,
        //         mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
        //         platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(), //todo change this to parent program id probably
        //         mints: vec![MARINADE_MSOL_MINT.to_string()],
        //         mints_qty_per_one_parent: vec![amt_per_parent],
        //         total_underlying_amounts: vec![Decimal::from(vault_balance)],
        //     }));
        //     info!("Schema updated with MintUnderlyings");
        // }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use std::{fs, rc::Rc};

    use env_logger;
    use log::LevelFilter;

    use solana_client::nonblocking::rpc_client::RpcClient;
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
    }
}
