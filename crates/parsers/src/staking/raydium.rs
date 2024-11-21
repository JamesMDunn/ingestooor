use std::sync::Arc;

use anyhow::{Context, Result};
use async_trait::async_trait;

use step_ingestooor_sdk::{
    dooot::Dooot,
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const RAYDIUM_STAKING_PROGRAM_ID: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";
pub struct RaydiumStaking;

#[async_trait]
impl TransactionParserTrait for RaydiumStaking {
    fn get_name(&self) -> &'static str {
        "RaydiumStaking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            RAYDIUM_STAKING_PROGRAM_ID.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        _dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        println!("RaydiumStaking invoked");
        write_txn_to_local_file(txn, "raydium_staking".into());

        let time = txn.get_block_time();
        let _blocktime = time.and_utc().timestamp() as u64;
        let accts = txn
            .iter_accounts()
            .filter(|p| p.owner_program == Some(RAYDIUM_STAKING_PROGRAM_ID));
        for acct in accts {
            println!("{:?}", acct.pubkey);
            println!("{:?}", acct.owner_program);
            println!("{:?}", acct.datum_changed);
            println!("{:?}", acct.pre_datum);
            println!("{:?}", acct.post_datum);
            let post_acct_data = acct
                .unpack_post_datum()?
                .context("cannot unpack post data")?;
            println!("{:?}", post_acct_data);
        }
        // return Err(anyhow::anyhow!("Ray_staking"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransactionParserTrait;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    #[tokio::test]
    async fn invoke_test() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/ray_staking/txn_raydium_staking_uAd7Hhfm1Bbjvk8iSzcNLSXVHpGyHsKqFb2FdRSkKUUoNbH7EiWpnEas96zX2xytwThsvnN4Gk4Km95mkk4hTnQ.json";
        let message_json = fs::read_to_string(path).unwrap();
        let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumStaking;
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
        println!("{:#?}", dooot);

        assert_eq!(dooot.len(), 0);
    }
}
use log;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn write_txn_to_local_file(decoded_transaction: &impl TransactionLike, str: String) {
    let signature = decoded_transaction.get_signature();
    let file_name = if signature.is_empty() {
        let start = SystemTime::now();
        let since_the_epoch = start
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards");
        format!("txn_{}_{}.json", str, since_the_epoch.as_secs())
    } else {
        format!("txn_{}_{}.json", str, signature)
    };

    log::info!("writing txn to file: {}", file_name);

    let serialized_txn =
        serde_json::to_string(decoded_transaction).expect("Unable to serialize txn");
    fs::write(file_name, serialized_txn).expect("Unable to write file");
}
