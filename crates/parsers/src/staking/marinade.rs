use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use anyhow::Context;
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

impl MarinadeFinance {
    pub fn get_total_sol(data: &[u8]) -> Decimal {
        let mut reader = &data[8..];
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
            .map_err(|e| {
                anyhow!(
                    "Error deserializing state_after while getting total: {:?}",
                    e
                )
            })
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
        let mut accounts = decoded_transaction
            .iter_accounts_filtered(|a| a.pubkey == MARINADE_STATE)
            .filter(|a| a.datum_changed);

        // Use the first (and only) account if it exists
        if let Some(account) = accounts.next() {
            let pre_data_option = account.unpack_pre_datum().context("expected str data")?;
            let post_data_option = account.unpack_post_datum().context("expected str data")?;

            let _pre_data = match pre_data_option {
                Some(data) => data,
                None => return Err(anyhow!("pre_data is None")),
            };

            let post_data = match post_data_option {
                Some(data) => data,
                None => return Err(anyhow!("post_data is None")),
            };

            let total_sol_supply = Self::get_total_sol(&post_data);
            let msol_supply = Self::get_msol_supply(&post_data);
            let total_active_balance = Self::get_total_active_balance(&post_data);
            let price_per_sol = if msol_supply.is_zero() {
                Decimal::zero()
            } else {
                total_sol_supply / msol_supply
            };
            let schema_underlying = Schema::MintUnderlyings(MintUnderlyingSchema {
                time: decoded_transaction.get_block_time(),
                mint_pubkey: MARINADE_MSOL_MINT.to_owned(),
                platform_program_pubkey: MARINADE_PROGRAM_ID.to_string(),
                mints: vec![SOL_MINT.to_string()],
                mints_qty_per_one_parent: vec![price_per_sol.to_f64().unwrap_or(0.0)],
                total_underlying_amounts: vec![total_active_balance],
            });
            schema.push(schema_underlying);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_test() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/marinade/txn_marinade_2LUunymVvw83ZvPtFjxnoyECaR8SEj8M6zoRus2mYVDNvSBSSRMHpBybYU5xVSd5AkNrnPBBGq7PhehZSSPNqH7Y.json";
        let message_json = fs::read_to_string(&path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser: MarinadeFinance = MarinadeFinance;
        parser
            .invoke(
                &decoded_txn,
                &mut dooot,
                cache.clone(),
                rpc.clone(),
                &step_utils,
            )
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        let dooot = dooot.get(0).unwrap();
        match dooot {
            Schema::MintUnderlyings(mint_underlying) => {
                assert_eq!(mint_underlying.mint_pubkey, MARINADE_MSOL_MINT);
                assert_eq!(mint_underlying.platform_program_pubkey, MARINADE_PROGRAM_ID);
                assert_eq!(mint_underlying.mints, vec![SOL_MINT.to_string()]);
                assert_eq!(
                    mint_underlying.mints_qty_per_one_parent,
                    vec![1.2226702269600085]
                );
                assert_eq!(
                    mint_underlying.total_underlying_amounts,
                    vec![Decimal::from(5178226377635173u64)]
                );
            }
            _ => panic!("Expected MintUnderlyings"),
        }
    }
}
