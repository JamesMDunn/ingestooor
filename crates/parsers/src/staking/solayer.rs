use crate::{TransactionParserFilter, TransactionParserTrait};
use async_trait::async_trait;
use std::sync::Arc;
use anyhow::Context;
use spl_token::solana_program::program_pack::Pack;
use spl_token::state::Mint;
use step_ingestooor_sdk::dooot::Dooot;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use tokio::sync::Mutex;
use step_ingestooor_sdk::utils::util_fns::get_partially_decoded_variant;

pub struct SolayerStaking;

const SOLAYER_PROGRAM_ID: &str = "endoLNCKTqDn8gSVnN2hDdpgACUPWHZTwoYnnMybpAT";

#[async_trait]
impl TransactionParserTrait for SolayerStaking {
    fn get_name(&self) -> &'static str {
        "SolayerStaking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SOLAYER_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        _dooots: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        println!("SolayerStaking invoked");
        // let blocktime = txn.get_block_time().and_utc().timestamp();

        let all_keys = txn.get_account_keys();
        println!("all_keys: {:?}", all_keys);

        let underlying_mint = txn.get_account_keys()[1].pubkey.to_string();
        let underlying_vault = txn.get_account_keys()[2].pubkey.to_string();
        let lala = txn.get_ix_tree();
        println!("lala: {:?}", lala);

        let ix_tree = txn.get_ix_tree()?;
        let root = ix_tree.root().context("No root in ix tree")?;
        let ix_iter = root.traverse_level_order().skip(1);
        for node in ix_iter {
            let instruction = node.data();
            let Some(instruction) = instruction.and_then(get_partially_decoded_variant) else {
                continue;
            };

            if instruction.program_id != SOLAYER_PROGRAM_ID {
                continue;
            }


            println!("instruction: {:?}", instruction);


        }

        let pre_vault_balance = txn
            .get_pre_token_account_balance(&underlying_vault)
            .ok()
            .flatten();
        let post_vault_balance = txn
            .get_post_token_account_balance(&underlying_vault)
            .ok()
            .flatten();

        let post_underlying_supply = txn
            .get_account_data_after(&underlying_mint)
            .ok()
            .flatten()
            .map(|bytes| Mint::unpack(&bytes))
            .transpose()?
            .map(|mint| mint.supply);

        println!("underlying_mint: {:?}", underlying_mint);
        println!("underlying_vault: {:?}", underlying_vault);
        println!("pre_vault_balance: {:?}", pre_vault_balance);
        println!("post_vault_balance: {:?}", post_vault_balance);
        println!("post_underlying_supply: {:?}", post_underlying_supply);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{SolayerStaking, TransactionParserTrait};
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    #[tokio::test]
    async fn test_solayer_staking() {
        let file = fs::read_to_string("./tests/solayer/solayer_delegate.json")
            .expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let solayer_staking = SolayerStaking;
        let mut dooots = vec![];
        let (cache, rpc, utils) = init_test_extras_bare().await;

        solayer_staking
            .invoke(&txn, &mut dooots, cache, rpc, &utils)
            .await
            .unwrap();

        assert_eq!(dooots.len(), 0);
    }
}
