use std::sync::{mpsc::SyncSender, Arc};

use anyhow::{anyhow, Context, Result};

use async_trait::async_trait;
use chrono::NaiveDateTime;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use solana_transaction_status::UiInstruction;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::decode_base64_compressed_data},
};
use tokio::sync::Mutex;

use crate::state_source::{AccountProvider, StateSource};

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
                let UiInstruction::Compiled(ix) = a.data().unwrap() else {
                    return None;
                };
                //if there was more than 1 stake pool program we'd have to somehow
                //hold onto which we matched so we can use in the platform_program_pubkey
                //in the output schema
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

            if pool_acct_data.len() != 611 {
                return Err(anyhow!("account wrong size"));
            };

            let mint = Pubkey::new_from_array(pool_acct_data[162..194].try_into()?);
            let vault = u64::from_le_bytes(pool_acct_data[258..266].try_into()?);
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

impl StateSource for StakePool {
    fn get_name(&self) -> &'static str {
        "Stake Pool"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) {
        let accts = acct_provider.program_accounts(
            SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM
                .try_into()
                .unwrap(),
            Some(&[
                0x01u8, 0xe5u8, 0x43u8, 0x29u8, 0x00u8, 0xe0u8, 0x47u8, 0x76u8,
            ]),
        );
        for acct in accts {
            let data = acct.account.data();
            if data.len() != 611 {
                log::info!("account wrong size {}", acct.pubkey);
                continue;
            }
            let mint = Pubkey::new_from_array(data[162..194].try_into().expect("mint fail"));
            let vault = u64::from_le_bytes(data[258..266].try_into().expect("vault fail"));
            let supply = u64::from_le_bytes(data[266..274].try_into().expect("supply fail"));

            let price_per_sol = vault as f64 / supply as f64;

            tx.send(Schema::MintUnderlyings(MintUnderlyingSchema {
                time: NaiveDateTime::from_timestamp_opt(acct_provider.get_block_time(), 0).unwrap(),
                mint_pubkey: mint.to_string(),
                platform_program_pubkey: SANCTUM_SINGLE_VALIDATOR_STAKE_POOL_PROGRAM.to_string(),
                mints: vec!["So11111111111111111111111111111111111111112".to_string()],
                mints_qty_per_one_parent: vec![price_per_sol],
                total_underlying_amounts: vec![vault.into()],
            }))
            .expect("send fail");
        }
    }
}
