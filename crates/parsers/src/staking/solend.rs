use std::sync::Arc;

use anyhow::{anyhow, Context};
use rust_decimal::Decimal;
use tokio::sync::Mutex;

use anyhow::Result;
use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct Solend;
pub const SOLEND_PROTOCOL_ID: &str = "So1endDq2YkqhipRh3WViPa8hdiSpxWy6z3Z6tMCpAo";

#[async_trait]
impl TransactionParserTrait for Solend {
    fn get_name(&self) -> &'static str {
        "Solend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SOLEND_PROTOCOL_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let tree = decoded_transaction.get_ix_tree()?;
        let root = tree.root().context("No root node found in ix tree")?;
        let ix_iter = root.traverse_level_order().skip(1);
        for node in ix_iter {
            let ix: &Option<&solana_transaction_status::UiInstruction> = node.data();
            let Some(ix) = ix.and_then(get_partially_decoded_variant) else {
                continue;
            };

            if ix.program_id != SOLEND_PROTOCOL_ID {
                continue;
            }

            let ix_data = bs58::decode(&ix.data).into_vec()?;

            let Some(tag) = ix_data.first() else {
                continue;
            };

            match tag {
                15 => {
                    let supply_acc = &ix.accounts[7];
                    let supply = decoded_transaction
                        .get_account_data_after(supply_acc)
                        .ok()
                        .and_then(|bytes| bytes)
                        .and_then(|bytes| {
                            bytes
                                .get(36..44)
                                .map(|b| b.try_into())
                                .transpose()
                                .ok()
                                .and_then(|b| b)
                                .map(u64::from_le_bytes)
                        });

                    let vault_acc_a = &ix.accounts[6];
                    let vault_a = decoded_transaction
                        .get_post_token_account_balance(&vault_acc_a.to_string())?
                        .ok_or_else(|| anyhow!("No post token balance supply"))?;
                    let mint_a = &ix.accounts[7];

                    let vault_acc_b: &String = &ix.accounts[8];
                    let mint_b = decoded_transaction
                        .get_token_account_data_by_key(&vault_acc_b.to_string())?
                        .mint;
                    let vault_b = decoded_transaction
                        .get_post_token_account_balance(vault_acc_b)?
                        .ok_or_else(|| anyhow!("No post token balance vault_b"))?;

                    let (a_per_parent, b_per_parent) = if supply == Some(0) {
                        (0.0, 0.0)
                    } else {
                        let a_per_parent = (vault_a as f64) / (supply.unwrap_or(1) as f64);
                        let b_per_parent = (vault_b as f64) / (supply.unwrap_or(1) as f64);

                        (a_per_parent, b_per_parent)
                    };
                    let mint_pk = &ix.accounts[0];

                    let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                        time: decoded_transaction.get_block_time(),
                        mint_pubkey: mint_pk.to_string(),
                        platform_program_pubkey: SOLEND_PROTOCOL_ID.to_string(),
                        mints: vec![mint_a.to_string(), mint_b],
                        mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
                        total_underlying_amounts: vec![
                            Decimal::from(vault_a),
                            Decimal::from(vault_b),
                        ],
                    });
                    println!("mint_underlying_dooot: {:#?}", mint_underlying_dooot);
                    dooot.push(mint_underlying_dooot);
                }
                _ => {
                    println!("tag not found");
                    continue;
                }
            }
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

    #[tokio::test]
    async fn invoke_test_15() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/solend/txn_solend_4BHe5qMNPohiBYeR5JZrNRtpaa9g8a4HcU9cNb4pHzwvRP8ZD4Jc9uhrah9dXHpKqc5XEK5fdQRWBJL37BatRA3y.json";
        let message_json = fs::read_to_string(path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser: Solend = Solend;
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
        assert_eq!(dooot.len(), 0);
    }
    #[tokio::test]
    async fn invoke_test_10() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/solend/txn_solend_4syoyHmT2LrfggcWCXrWJpi2cSqypJaGwkCbMKsRxBRA3Xr7NdekNv8cZ15sdp97uaxCTuWhY3kUKf2d1FBTXpnp.json";
        let message_json = fs::read_to_string(path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser: Solend = Solend;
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
        assert_eq!(dooot.len(), 0);
    }
}
