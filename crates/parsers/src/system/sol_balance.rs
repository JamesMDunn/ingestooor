use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use step_ingestooor_sdk::schema::SolBalanceSchema;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
};
use tokio::sync::Mutex;

pub struct SolBalance;
#[async_trait]
impl TransactionParserTrait for SolBalance {
    fn get_name(&self) -> &'static str {
        "SOL Balance"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::None]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let account_keys = decoded_transaction.get_account_keys();
        let pre_balances = decoded_transaction.get_pre_balances();
        let post_balances = decoded_transaction.get_post_balances();

        for (index, a) in account_keys.iter().enumerate() {
            if !a.writable {
                continue;
            }
            let pre_balance = pre_balances.get(index).unwrap();
            let post_balance = post_balances.get(index).unwrap();
            if pre_balance != post_balance {
                let owner_pubkey = a.pubkey.to_string();
                let balance_schema = Schema::SolBalance(SolBalanceSchema {
                    time: decoded_transaction
                        .get_blocktime_as_naive_datetime()
                        .unwrap(),
                    account_pubkey: owner_pubkey,
                    balance: Decimal::from(*post_balance),
                });
                schema.push(balance_schema.clone());
            }
        }
        Ok(())
    }
}

impl StateSource for SolBalance {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) {
        let time = acct_provider.get_block_time();
        let time_stamp = NaiveDateTime::from_timestamp_opt(time, 0).unwrap();
        acct_provider.all_accounts().for_each(|a| {
            if a.account.lamports() == 0 {
                return;
            }
            let account_pubkey = a.pubkey.to_string();
            let balance_schema = Schema::SolBalance(SolBalanceSchema {
                time: time_stamp,
                account_pubkey,
                balance: Decimal::from(a.account.lamports()),
            });
            tx.send(balance_schema).unwrap();
        });
    }
    fn get_name(&self) -> &'static str {
        "SOL Balance"
    }
    fn is_single_schema(&self) -> bool {
        true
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

        let message_json = fs::read_to_string("./tests/sol_balance/sol_balance.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = SolBalance;
        parser
            .invoke(&decoded_txn, &mut schema, cache, rpc, &step_utils)
            .await
            .unwrap();

        println!("schema: {:#?}", schema);

        let Schema::SolBalance(balance_schema) = &schema[0] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "HzuK5PCN6gi8gaKHZwRMhXS4sJiHyUFM3dtBHXLykVQU";
        let expected_balance = Decimal::from(1504951441);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);

        let Schema::SolBalance(balance_schema) = &schema[1] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "CKttbFuPAN6pEnX3Wz5Fva2U23gWyq5h4ekb8dyncURX";
        let expected_balance = Decimal::from(130567965520u64);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);

        let Schema::SolBalance(balance_schema) = &schema[2] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL";
        let expected_balance = Decimal::from(954046);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);

        let Schema::SolBalance(balance_schema) = &schema[3] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "5PAmrLHaPnH95QqiCQ5x9Hn5MPGQZmQhKuL1kyS24r7G";
        let expected_balance = Decimal::from(72891868450u64);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);

        let Schema::SolBalance(balance_schema) = &schema[4] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "AbcuyoPeYnddzFoFQudsiFka8qd6tTwvLgxwtpTKTpKC";
        let expected_balance = Decimal::from(1480573676862u64);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);

        let Schema::SolBalance(balance_schema) = &schema[5] else {
            panic!("Expected a sol balance schema");
        };

        let expected_owner_pubkey = "B6YvSdbUpH3NH7oWp9LM7rXCh4agtJQmwvyKpiYqqz5s";
        let expected_balance = Decimal::from(51355343737u64);

        let actual_owner_pubkey = balance_schema.account_pubkey.to_string();
        let actual_balance = balance_schema.balance;

        assert_eq!(expected_owner_pubkey, actual_owner_pubkey);
        assert_eq!(expected_balance, actual_balance);
    }
}
