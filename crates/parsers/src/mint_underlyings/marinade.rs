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
use step_ingestooor_sdk::utils::util_fns::decode_base64_compressed_data;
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
        // Filter accounts that are writable, match MARINADE_STATE, and where datum_changed is true
        let mut accounts = decoded_transaction
            .iter_accounts_filtered(|a| a.writable && a.pubkey == MARINADE_STATE)
            .filter(|account| account.datum_changed && account.pubkey == MARINADE_STATE);

        // Use the first (and only) account if it exists
        if let Some(account) = accounts.next() {
            if account.datum_changed {
                let data = decode_base64_compressed_data(account.post_datum.unwrap())
                    .expect("expected str data");

                // Deserialize the account data
                let mut reader = &data[8..]; // Skip the discriminator
                let state = State::deserialize(&mut reader)
                    .map_err(|e| anyhow!("Error deserializing state_after: {:?}", e))?;

                // If the prices are different, proceed with the balance calculations
                let total_active_balance =
                    Decimal::from(state.validator_system.total_active_balance);
                let total_cooling_down =
                    Decimal::from(state.stake_system.delayed_unstake_cooling_down)
                        + Decimal::from(state.emergency_cooling_down);
                let reserve = Decimal::from(state.available_reserve_balance);
                let circulating_ticket_balance = Decimal::from(state.circulating_ticket_balance);
                let msol_supply = Decimal::from(state.msol_supply);

                let price_per_sol = if msol_supply.is_zero() {
                    Decimal::zero()
                } else {
                    (total_active_balance + total_cooling_down + reserve
                        - circulating_ticket_balance)
                        / msol_supply
                };
                let schema_underlying = Schema::MintUnderlyings(MintUnderlyingSchema {
                    time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                    mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
                    platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(),
                    mints: vec![SOL_MINT.to_string()],
                    mints_qty_per_one_parent: vec![price_per_sol.to_f64().unwrap_or(0.0)],
                    total_underlying_amounts: vec![total_active_balance],
                });
                log::debug!("schema_underlying: {:#?}", schema_underlying);
                schema.push(schema_underlying);
                log::info!("Marinade Finance MSOL Staking schema updated");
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
                log::info!("test txn parsed successfully no price changes expected");
            }
            Err(e) => {
                log::error!("Failed to decode transaction: {:#?}", e);
                return;
            }
        };
    }
}
