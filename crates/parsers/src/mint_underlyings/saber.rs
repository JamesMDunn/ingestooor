use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const SABER_PROGRAM_ID: &str = "SSwpkEEcbUqx4vtoEByFjSkhKdCT862DNVb52nZg1UZ";
pub const SWAP_TOKEN_INFO_SIZE: usize = 97;
pub const TOKEN_A_INFO_OFFSET: usize = 107;
pub const TOKEN_B_INFO_OFFSET: usize = 107 + SWAP_TOKEN_INFO_SIZE;

pub struct SaberPools;

#[async_trait]
impl TransactionParserTrait for SaberPools {
    fn get_name(&self) -> &'static str {
        "SaberPools"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(SABER_PROGRAM_ID.into())]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accts = txn
            .iter_accounts()
            .filter(|a| a.datum_changed && a.owner_program.is_some_and(|p| p == SABER_PROGRAM_ID));

        for acct in accts {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!("Saber post datum is empty. Most likely closed acct");
                continue;
            };

            if post.len() != 395 {
                log::warn!(
                    "Saber post datum has unexpected length: {} {}",
                    post.len(),
                    txn.get_signature()
                );
                continue;
            }

            let token_a_info =
                &post[TOKEN_A_INFO_OFFSET..TOKEN_A_INFO_OFFSET + SWAP_TOKEN_INFO_SIZE];
            let token_b_info =
                &post[TOKEN_B_INFO_OFFSET..TOKEN_B_INFO_OFFSET + SWAP_TOKEN_INFO_SIZE];

            let token_reserve_a = &token_a_info[0..32];
            let token_mint_a = &token_a_info[32..64];

            let token_reserve_b = &token_b_info[0..32];
            let token_mint_b = &token_b_info[32..64];

            let lp_mint = &post[TOKEN_B_INFO_OFFSET + SWAP_TOKEN_INFO_SIZE
                ..TOKEN_B_INFO_OFFSET + SWAP_TOKEN_INFO_SIZE + 32];
        }
        Ok(())
    }
}
