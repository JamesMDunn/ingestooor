use std::rc::Rc;

use solana_client::nonblocking::rpc_client::RpcClient;

use crate::rpc::RpcInstance;

use super::step_utils::StepUtils;

/// Initializes the `cache`, `step_utils`, and `rpc_client` for use in tests, intended to NOT be used.
/// This is just a shorthand for initializing these objects
pub async fn init_test_extras_bare() -> (RpcInstance, Rc<StepUtils>) {
    let utils = Rc::new(StepUtils::new(None));
    let rpc = RpcInstance::new(RpcClient::new(
        "https://api.mainnet-beta.solana.com/".into(),
    ));

    (rpc, utils)
}
