use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_idl_gens::RefFromByteRef;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::Schema,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const SABER_PROGRAM_ID: &str = "SSwpkEEcbUqx4vtoEByFjSkhKdCT862DNVb52nZg1UZ";
pub const TOKEN_INFO_OFFSET: usize = 107;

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

            let info_slice = &post[TOKEN_INFO_OFFSET..];
            // Read first 32 bytes as token A reserve
            let token_a_reserve = Pubkey::from_bytes(&info_slice[0..32]).map_err(|e| anyhow!(e))?;
            // Read next 32 bytes as token B reserve
            let token_b_reserve =
                Pubkey::from_bytes(&info_slice[32..64]).map_err(|e| anyhow!(e))?;
            // Read next 32 bytes as pool token mint
            let pool_mint = Pubkey::from_bytes(&info_slice[64..96]).map_err(|e| anyhow!(e))?;
            // Read next 32 bytes as token A mint
            let token_a_mint = Pubkey::from_bytes(&info_slice[96..128]).map_err(|e| anyhow!(e))?;
            // Read next 32 bytes as token B mint
            let token_b_mint = Pubkey::from_bytes(&info_slice[128..160]).map_err(|e| anyhow!(e))?;
        }
        Ok(())
    }
}
