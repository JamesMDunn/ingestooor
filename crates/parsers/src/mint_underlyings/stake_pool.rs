use std::sync::Arc;

use anyhow::{anyhow, Context, Result};

use async_trait::async_trait;
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::UiInstruction;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::decode_base64_compressed_data},
};
use tokio::sync::Mutex;

pub struct StakePool;

const SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM: &str =
    "SP12tWFxD9oJsVWNavTTBZvMbA6gkAmxtVgxdqvyvhY";

#[async_trait]
impl crate::TransactionParserTrait for StakePool {
    fn get_name(&self) -> &'static str {
        "Stake Pool (Sanctum only rn)"
    }
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::AccountId(
            SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accounts = decoded_transaction.get_account_keys();
        let tree = decoded_transaction.get_ix_tree()?;
        let ixs = tree
            .root()
            .context("no root")?
            .traverse_level_order()
            .skip(1)
            .filter_map(|a| {
                let UiInstruction::Compiled(ix) = a.data().to_owned()? else {
                    return None;
                };
                if accounts[ix.program_id_index as usize].pubkey
                    == SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM
                {
                    Some(ix)
                } else {
                    None
                }
            });
        for ix in ixs {
            //check if is writable
            let stake_account = &accounts[ix.accounts[0] as usize];
            if !stake_account.writable {
                continue;
            }

            let post_datums = decoded_transaction
                .get_post_datums()
                .as_ref()
                .context("post datums")?;
            let post_data_string = post_datums
                //stake pool is first account in ALL ixs
                .get(ix.accounts[0] as usize)
                .context("finding account index")?
                .as_ref()
                .context("data exists")?;

            let pool_acct_data =
                decode_base64_compressed_data(post_data_string).context("decompress and decode")?;

            if pool_acct_data.len() != 619 {
                return Err(anyhow!("account wrong size"));
            };

            let mint = Pubkey::new_from_array(pool_acct_data[170..202].try_into()?);
            let vault = u64::from_le_bytes(pool_acct_data[274..282].try_into()?);
            let supply = u64::from_le_bytes(pool_acct_data[266..274].try_into()?);

            if supply == 0 {
                continue;
            };

            let price_per_sol = vault as f64 / supply as f64;
            schema.push(Schema::MintUnderlyings(MintUnderlyingSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                mint_pubkey: mint.to_string(),
                platform_program_pubkey: SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.to_string(),
                mints: vec!["So11111111111111111111111111111111111111112".to_string()],
                mints_qty_per_one_parent: vec![price_per_sol],
                total_underlying_amounts: vec![vault.into()],
            }));
        }
        Ok(())
    }
}

