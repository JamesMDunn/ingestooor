use std::{fs, sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use tokio::sync::Mutex;

use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::Dooot,
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct Solend;
pub const SOLEND_PROTOCOL_ID: &str = "993dVFL2uXWYeoXuEBFXR4BijeXdTv4s6BzsCjJZuwqk";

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

#[async_trait]
impl TransactionParserTrait for Solend {
    fn get_name(&self) -> &'static str {
        "Marinade Finance MSOL Staking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SOLEND_PROTOCOL_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        _dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        write_txn_to_local_file(decoded_transaction, "solend".to_string());
        println!("solend invoked");
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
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
        let path = "./tests/solend/txn_solend_2LUunymVvw83ZvPtFjxnoyECaR8SEj8M6zoRus2mYVDNvSBSSRMHpBybYU5xVSd5AkNrnPBBGq7PhehZSSPNqH7Y.json";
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
