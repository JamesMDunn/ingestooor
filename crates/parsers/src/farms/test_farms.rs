use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use rust_decimal::{prelude::FromPrimitive, Decimal};
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_sdk::{
    dooot::{Dooot, FarmInfoDooot, FarmInfoUnderlyingMintVault, GFarmStateDooot, UFarmStateDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct TestFarms;

#[async_trait]
impl TransactionParserTrait for TestFarms {
    fn get_name(&self) -> &'static str {
        "TestFarms"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::None]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc: RpcInstance,
        _utils: &StepUtils,
    ) -> Result<()> {
        // log::warn!("TestFarms invoked");
        let user = Pubkey::new_unique();
        let program_pubkey = Pubkey::new_unique();
        let farm_id = Pubkey::new_unique();
        let deposit_mint = Pubkey::new_unique();
        let deposit_vault = Pubkey::new_unique();
        let reward_mint = Pubkey::new_unique();
        let reward_vault = Pubkey::new_unique();
        // Info first
        let info_dooot = Dooot::FarmInfo(FarmInfoDooot {
            farm_pubkey: farm_id.to_string(),
            program_pubkey: program_pubkey.to_string(),
            deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                mint: deposit_mint.to_string(),
                vault: deposit_vault.to_string(),
            }],
            reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                mint: reward_mint.to_string(),
                vault: reward_vault.to_string(),
            }],
        });

        dooots.push(info_dooot);

        // Then GState
        let gstate_dooot = Dooot::FarmGState(GFarmStateDooot {
            farm_pubkey: farm_id.to_string(),
            last_updated_slot: None,
            time: txn.get_block_time(),
            reward_rates: vec![Decimal::from_f64(0.123081203).unwrap()],
            reward_tokens_per_token_stored: vec![Decimal::from_f32(0.123081203).unwrap()],
        });

        dooots.push(gstate_dooot);

        // Then UState
        let ustate_dooot = Dooot::FarmUState(UFarmStateDooot {
            farm_pubkey: farm_id.to_string(),
            user_pubkey: user.to_string(),
            last_updated_slot: None,
            time: txn.get_block_time(),
            token_deposits: vec![Decimal::from(1000000000000000000u64)],
            reward_tokens_pending: vec![Decimal::from(1000000000000000000u64)],
            reward_tokens_complete: vec![Decimal::from(0u64)],
        });

        dooots.push(ustate_dooot);

        Ok(())
    }
}
