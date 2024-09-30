use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use anyhow::Context;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use std::fs;
use std::sync::Arc;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;
use step_ingestooor_idl_gens::marinade_finance_gen::State;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{MintUnderlyingSchema, Schema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use tokio::sync::Mutex;

fn write_txn_to_local_file(decoded_transaction: &impl TransactionLike, str: String) {
    let signature = decoded_transaction.get_signature();
    let filename = if signature.is_empty() {
        let start = SystemTime::now();
        let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap();
        format!("txn_{}_{}.json", str, since_the_epoch.as_secs())
    } else {
        format!("txn_{}_{}.json", str, signature)
    };
    log::info!("Writing transaction to file: {}", filename);
    fs::write(
        filename,
        serde_json::to_string(decoded_transaction).unwrap(),
    )
    .unwrap();
}

pub struct MarinadeFinance;

pub const MARINADE_MSOL_MINT: &str = "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So";
pub const MARINADE_STATE: &str = "8szGkuLTAux9XMgZ2vtY39jVSowEcpBfFfD8hXSEqdGC";
pub const MARINADE_PROGRAM_ID: &str = "MarBmsSgKXdrN1egZf5sqe1TMai9K1rChYNDJgjq7aD";
pub const SOL_MINT: &str = "So11111111111111111111111111111111111111112";

impl MarinadeFinance {
    pub fn get_total_sol(data: &[u8]) -> Decimal {
        let mut reader = &data[8..]; // Skip the discriminator
        let state = State::deserialize(&mut reader)
            .map_err(|e| anyhow!("Error deserializing state_after: {:?}", e))
            .unwrap();
        let total_active_balance = Decimal::from(state.validator_system.total_active_balance);
        let total_cooling_down = Decimal::from(state.stake_system.delayed_unstake_cooling_down)
            + Decimal::from(state.emergency_cooling_down);
        let reserve = Decimal::from(state.available_reserve_balance);
        let circulating_ticket_balance = Decimal::from(state.circulating_ticket_balance);

        total_active_balance + total_cooling_down + reserve - circulating_ticket_balance
    }
    pub fn get_msol_supply(data: &[u8]) -> Decimal {
        let mut reader = &data[8..]; // Skip the discriminator
        let state = State::deserialize(&mut reader)
            .map_err(|e| anyhow!("Error deserializing state_after: {:?}", e))
            .unwrap();
        Decimal::from(state.msol_supply)
    }
    pub fn get_total_active_balance(data: &[u8]) -> Decimal {
        let mut reader = &data[8..]; // Skip the discriminator
        let state = State::deserialize(&mut reader)
            .map_err(|e| anyhow!("Error deserializing state_after: {:?}", e))
            .unwrap();
        Decimal::from(state.validator_system.total_active_balance)
    }
}

#[async_trait]
impl TransactionParserTrait for MarinadeFinance {
    fn get_name(&self) -> &'static str {
        "Marinade Finance MSOL Staking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::AccountId(
            MARINADE_STATE.to_string(),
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
        println!("Marinade Finance MSOL Staking invoked");
        write_txn_to_local_file(decoded_transaction, "marinade".to_string());
        // log::info!("Marinade Finance MSOL Staking invoked");
        println!("Transaction signature: {:?}", decoded_transaction.get_signature());
        // Filter accounts that are writable, match MARINADE_STATE, and where datum_changed is true
        // let mut accounts = decoded_transaction
        //     .iter_accounts_filtered(|a| a.pubkey == MARINADE_STATE)
        //     .filter(|a| a.datum_changed);
        let mut accounts = decoded_transaction
        .iter_accounts_filtered(|a| a.pubkey == MARINADE_STATE)
        .filter(|a| a.datum_changed);
        // Use the first (and only) account if it exists
        if let Some(account) = accounts.next() {
            let pre_data_option = account.unpack_pre_datum().context("expected str data")?;
            let post_data_option = account.unpack_post_datum().context("expected str data")?;

            let pre_data = match pre_data_option {
                Some(data) => data,
                None => return Err(anyhow!("pre_data is None")),
            };

            let post_data = match post_data_option {
                Some(data) => data,
                None => return Err(anyhow!("post_data is None")),
            };

            let pre_sol_supply = Self::get_total_sol(&pre_data);
            let post_sol_supply = Self::get_total_sol(&post_data);

            if pre_sol_supply != post_sol_supply {
                write_txn_to_local_file(decoded_transaction, "marinade_changed".to_string());

                let total_sol_supply = Self::get_total_sol(&post_data);
                println!("Total SOL supply: {:?}", total_sol_supply);

                let msol_supply = Self::get_msol_supply(&post_data);
                println!("MSOL supply: {:?}", msol_supply);

                let total_active_balance = Self::get_total_active_balance(&post_data);
                println!("Total active balance: {:?}", total_active_balance);

                let price_per_sol = if msol_supply.is_zero() {
                    Decimal::zero()
                } else {
                    total_sol_supply / msol_supply
                };
                println!("Price per SOL: {}", price_per_sol);

                let schema_underlying = Schema::MintUnderlyings(MintUnderlyingSchema {
                    time: decoded_transaction.get_block_time(),
                    mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
                    platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(),
                    mints: vec![SOL_MINT.to_string()],
                    mints_qty_per_one_parent: vec![price_per_sol.to_f64().unwrap_or(0.0)],
                    total_underlying_amounts: vec![total_active_balance],
                });
                log::debug!("schema_underlying: {:#?}", schema_underlying);
                println!("Schema underlying: {:#?}", schema_underlying);
                schema.push(schema_underlying);
                log::info!("Marinade Finance MSOL Staking schema updated");
                println!("Marinade Finance MSOL Staking schema updated");
            }
        } else {
            println!("No matching account found");
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};
    // use glob::glob; // Add this to read multiple files
    use super::*;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };

    #[tokio::test]
    async fn invoke_test() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        // Use glob to find all JSON files in the folder
        // for entry in glob("./tests/marinade/*.json").expect("Failed to read glob pattern") {
            // match entry {
                // Ok(path) => {

                    let path = "./tests/marinade/txn_2KSNX73cUHFYPE72nzGNgWBV2ZwimkCy1vJ73M3U8vsBv9s9EHYvzki5P2KvhgNZQHf8ZSaHgQhu5bX8rWTo2UrL.json";
                    let message_json = fs::read_to_string(&path).unwrap();
                    let decoded_txn: Result<DecodedTransaction, serde_json::Error> =
                        serde_json::from_str(&message_json);
                    match decoded_txn {
                        Ok(txn) => {
                            let step_utils = Rc::new(StepUtils::new(None));
                            let mut schema = vec![];
                            let parser: MarinadeFinance = MarinadeFinance;
                            parser
                                .invoke(&txn, &mut schema, cache.clone(), rpc.clone(), &step_utils)
                                .await
                                .unwrap();
                            log::info!("Test txn parsed successfully for file: {:?}", path);
                            println!(
                                "Test transaction parsed successfully for file: {:?}, no price changes expected",
                                path
                            );
                        }
                        Err(e) => {
                            log::error!("Failed to decode transaction in file {:?}: {:#?}", path, e);
                            println!("Failed to decode transaction in file {:?}: {:#?}", path, e);
                        }
                    };
                // }
                // Err(e) => println!("Failed to process file: {:?}", e),
            // }
        // }
    }
}
