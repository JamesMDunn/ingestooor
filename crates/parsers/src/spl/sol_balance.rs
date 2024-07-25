use anyhow::Result;
use std::sync::Arc;

use async_trait::async_trait;
use rust_decimal::prelude::Zero;
use rust_decimal::Decimal;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use step_ingestooor_sdk::schema::SolBalanceSchema;
use step_ingestooor_sdk::utils::constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        constants::SYSTEM_PROGRAM_ID, step_utils::StepUtils,
        sys_ixs::SystemProgramParsedInstruction,
    },
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct SolBalance;

#[async_trait]
impl TransactionParserTrait for SolBalance {
    fn get_name(&self) -> &'static str {
        "SOL Balance"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::None,
        ]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {

        decoded_transaction.get_account_keys().iter().for_each(|a| {
            let diff = decoded_transaction.get_pre_balances() - decoded_transaction.get_post_balances();
            schema.concat(Schema::SolBalance(SolBalanceSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                owner_pubkey: a,
                balance: Decimal::from(decoded_transaction.get_post_balances()),
            }));
        });

        for ix in decoded_transaction.get_flattened_ixs() {
            if let UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) = &ix.instruction {
                if parsed.program_id != SYSTEM_PROGRAM_ID {
                    continue;
                }

                let des_ix = serde_json::from_value::<SystemProgramParsedInstruction>(
                    parsed.parsed.clone(),
                )?;

                if let SystemProgramParsedInstruction::SystemTransfer(sol_balance_ix) = des_ix {
                    let transferred_amount = sol_balance_ix.lamports;
                    let post_balances = decoded_transaction.get_post_balances();
                    if !transferred_amount.is_zero() {
                        let sol_schema = Schema::SolBalance(SolBalanceSchema {
                            time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                            owner_pubkey: sol_balance_ix.source,
                            balance: Decimal::from(post_balances[0]),
                        });
                        schema.push(sol_schema.clone());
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

        let message_json = fs::read_to_string("./tests/sol_balance/sol_transfer.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = SolBalance;
        parser
            .invoke(&decoded_txn, &mut schema, cache, rpc, &step_utils)
            .await
            .unwrap();

        let Schema::SolBalance(balance_schema) = &schema[0] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_balance = Decimal::from(1966801401);

        let actual_owner_pubkey = balance_schema.owner_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);
    }
}
