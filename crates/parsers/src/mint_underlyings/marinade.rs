use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use std::sync::Arc;
use step_ingestooor_idl_gens::marinade_finance_gen::State;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::{MintUnderlyingSchema, Schema};
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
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
        log::info!("Marinade Finance MSOL Staking invoked");
        let accounts_iter = decoded_transaction.get_account_keys();
        for acc in accounts_iter {
            if acc.pubkey == MARINADE_STATE {
                // Get the account data for both before and after states
                let before = decoded_transaction
                    .get_account_data_before(MARINADE_STATE)?
                    .ok_or(anyhow!("No account data before"))?;
                let after = decoded_transaction
                    .get_account_data_after(MARINADE_STATE)?
                    .ok_or(anyhow!("No account data after"))?;
                if before.len() != 2616 || after.len() != 2616 {
                    return Err(anyhow!("Account data size mismatch: expected 2616 bytes"));
                }

                // Deserialize the account data
                let mut reader_before = &before[8..]; // Skip the discriminator
                let state_before = State::deserialize(&mut reader_before)
                    .map_err(|e| anyhow!("Error deserializing state_before: {:?}", e))?;
                let mut reader_after = &after[8..]; // Skip the discriminator
                let state_after = State::deserialize(&mut reader_after)
                    .map_err(|e| anyhow!("Error deserializing state_after: {:?}", e))?;

                // Extract msol_price_before and msol_price_after
                let msol_price_before = Decimal::from(state_before.msol_price);
                let msol_price_after = Decimal::from(state_after.msol_price);

                // If the prices are different, proceed with the balance calculations
                if msol_price_before != msol_price_after {
                    let total_cooling_down_before =
                        Decimal::from(state_before.stake_system.delayed_unstake_cooling_down)
                            + Decimal::from(state_before.emergency_cooling_down);
                    let total_active_balance_before =
                        Decimal::from(state_before.validator_system.total_active_balance);
                    let reserve_before = Decimal::from(state_before.available_reserve_balance);
                    let circulating_ticket_balance_before =
                        Decimal::from(state_before.circulating_ticket_balance);
                    let msol_supply_before = Decimal::from(state_before.msol_supply);

                    let total_active_balance_after =
                        Decimal::from(state_after.validator_system.total_active_balance);
                    let total_cooling_down_after =
                        Decimal::from(state_after.stake_system.delayed_unstake_cooling_down)
                            + Decimal::from(state_after.emergency_cooling_down);
                    let reserve_after = Decimal::from(state_after.available_reserve_balance);
                    let circulating_ticket_balance_after =
                        Decimal::from(state_after.circulating_ticket_balance);
                    let msol_supply_after = Decimal::from(state_after.msol_supply);

                    let price_per_sol_after = if msol_supply_after.is_zero() {
                        Decimal::zero() // Handle the case where msol_supply == 0
                    } else {
                        (total_active_balance_after + total_cooling_down_after + reserve_after
                            - circulating_ticket_balance_after)
                            / msol_supply_after
                    };

                    let price_per_sol_before = if msol_supply_before.is_zero() {
                        Decimal::zero() // Handle the case where msol_supply == 0
                    } else {
                        (total_active_balance_before + total_cooling_down_before + reserve_before
                            - circulating_ticket_balance_before)
                            / msol_supply_before
                    };

                    let msol_price_diff = price_per_sol_after - price_per_sol_before;

                    // If there's a significant difference, update the schema
                    if !msol_price_diff.is_zero() {
                        schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
                            time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                            mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
                            platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(),
                            mints: vec![SOL_MINT.to_string()],
                            mints_qty_per_one_parent: vec![price_per_sol_after
                                .to_f64()
                                .unwrap_or(0.0)],
                            total_underlying_amounts: vec![total_active_balance_after],
                        }));
                        log::info!("Marinade Finance MSOL Staking schema updated");
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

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
        let message_json = fs::read_to_string("./tests/marinade/txn_copy.json").unwrap();
        let decoded_txn: Result<DecodedTransaction, serde_json::Error> =
            serde_json::from_str(&message_json);
        match decoded_txn {
            Ok(txn) => {
                let step_utils = Rc::new(StepUtils::new(None));
                let mut schema = vec![];
                let parser: MarinadeFinance = MarinadeFinance;
                parser
                    .invoke(&txn, &mut schema, cache, rpc, &step_utils)
                    .await
                    .unwrap();
                log::info!("test txn parsed successfully");
            }
            Err(e) => {
                log::error!("Failed to decode transaction: {:#?}", e);
                return;
            }
        };
    }
}
