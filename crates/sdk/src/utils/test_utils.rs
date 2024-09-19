use std::{rc::Rc, sync::Arc};

use solana_client::nonblocking::rpc_client::RpcClient;
use tokio::sync::Mutex;

use crate::{
    rpc::RpcInstance, structs::simple_mem_cache::SimpleMemCache, trait_defs::cache::CacheLike,
};

use super::step_utils::StepUtils;

/// Initializes the `cache`, `step_utils`, and `rpc_client` for use in tests, intended to NOT be used.
/// This is just a shorthand for initializing these objects
pub async fn init_test_extras_bare() -> (Arc<Mutex<SimpleMemCache>>, RpcInstance, Rc<StepUtils>) {
    let cache = Arc::new(Mutex::new(SimpleMemCache::new("redis_url".into()).await));
    let utils = Rc::new(StepUtils::new(None));
    let rpc = RpcInstance::new(RpcClient::new(
        "https://api.mainnet-beta.solana.com/".into(),
    ));

    (cache, rpc, utils)
}
