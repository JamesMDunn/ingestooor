use solana_sdk::pubkey::Pubkey;

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use step_ingestooor_sdk::dooot::UFarmStateDooot;
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
use step_ingestooor_sdk::{
    dooot::{Dooot, FarmInfoDooot, FarmInfoUnderlyingMintVault, GFarmStateDooot},
    trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

pub const RAYDIUM_STAKING_PROGRAM_ID: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";
pub const RAY_TOKEN: &str = "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R";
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
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();

            let accts = txn
                .iter_accounts()
                .filter(|p| p.owner_program == Some(RAYDIUM_STAKING_PROGRAM_ID));

            for acct in accts {

                let was_created = acct.pre_datum.is_none();

                if let Some(data) = acct.unpack_post_datum()? {
                    if !acct.datum_changed {
                        continue;
                    }

                    match data.len() {
                        200 => {
                            let farm = RaydiumFarmStateV3::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                            if was_created{
                                let farm_info = FarmInfoDooot {
                                    farm_pubkey: acct.pubkey.to_string(),
                                    program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                    deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                        mint: RAY_TOKEN.to_string(),
                                        vault: farm.lp_vault.to_string(),
                                    }],
                                    reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                        mint: RAY_TOKEN.to_string(),
                                        vault: farm.reward_vault.to_string(),
                                    }],
                                };
                                println!("{:#?}", farm_info);
                                dooot.push(Dooot::FarmInfo(farm_info));
                            }
                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(farm.last_slot)),
                                reward_rates: vec![Decimal::from(farm.per_slot_reward)],
                                reward_tokens_per_token_stored: vec![RAY_TOKEN.to_string()],
                            };
                            println!("{:#?}", global_farm_dooot);
                            dooot.push(Dooot::GFarmState(global_farm_dooot));
                        }
                        88 => {
                            let farm = RaydiumFarmLedgerV3_1::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                            let reward_debt = Decimal::from(farm.reward_debts[0]);
                            let deposited = Decimal::from(farm.deposited);

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None,
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: farm.owner.to_string(),
                                token_deposits: vec![deposited],
                                reward_tokens_pending: vec![(deposited - reward_debt).max(Decimal::ZERO)],
                                reward_tokens_complete: vec![reward_debt],
                            };
                            println!("{:#?}", user_farm_dooot);
                            dooot.push(Dooot::UFarmState(user_farm_dooot));
                        }
                        232 => {
                            let farm = RaydiumFarmLedgerV3_2::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                            let reward_tokens_pending: Vec<Decimal> = farm
                                .reward_debts
                                .iter()
                                .map(|&debt| {
                                    (Decimal::from(farm.deposited) - Decimal::from(debt))
                                        .max(Decimal::ZERO)
                                })
                                .collect();

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(farm.state)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: farm.owner.to_string(),
                                token_deposits: vec![Decimal::from(farm.deposited)],
                                reward_tokens_pending,
                                reward_tokens_complete: vec![Decimal::from(farm.reward_debts[0])],
                            };
                            println!("{:#?}", user_farm_dooot);
                            dooot.push(Dooot::UFarmState(user_farm_dooot));
                        }
                        _ => {
                            continue;
                        }
                    }
                }
            }

        Ok(())
    }

}

impl StateSource for RaydiumStaking {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let raydium_pk = RAYDIUM_STAKING_PROGRAM_ID.parse::<Pubkey>()?;
        let raydium_accts_iter = acct_provider.program_accounts(raydium_pk, None);

        for acct in raydium_accts_iter {
            let data = acct.account.data();
            let account_size = data.len();

            match account_size {
                200 => {
                    let farm = RaydiumFarmStateV3::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                    let reward_rates = Decimal::from(farm.per_slot_reward);

                    let farm_info = FarmInfoDooot {
                        farm_pubkey: acct.pubkey.to_string(),
                        program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                        deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                            mint: RAY_TOKEN.to_string(),
                            vault: farm.lp_vault.to_string(),
                        }],
                        reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                            mint: RAY_TOKEN.to_string(),
                            vault: farm.reward_vault.to_string(),
                        }],
                    };
                    let _= tx.send(Dooot::FarmInfo(farm_info));

                    let global_farm_dooot = GFarmStateDooot {
                        time,
                        farm_pubkey: acct.pubkey.to_string(),
                        last_updated_slot: Some(Decimal::from(farm.last_slot)),
                        reward_rates: vec![reward_rates],
                        reward_tokens_per_token_stored: vec![RAY_TOKEN.to_string()],
                    };
                    let _ = tx.send(Dooot::GFarmState(global_farm_dooot));
                }
                88 => {
                    let farm = RaydiumFarmLedgerV3_1::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                    let reward_debt = Decimal::from(farm.reward_debts[0]);
                    let deposited = Decimal::from(farm.deposited);

                    let user_farm_dooot = UFarmStateDooot {
                        time,
                        last_updated_slot: None,
                        farm_pubkey: acct.pubkey.to_string(),
                        user_pubkey: farm.owner.to_string(),
                        token_deposits: vec![deposited],
                        reward_tokens_pending: vec![(deposited - reward_debt).max(Decimal::ZERO)],
                        reward_tokens_complete: vec![reward_debt],
                    };
                    let _ = tx.send(Dooot::UFarmState(user_farm_dooot));
                }
                232 => {
                    let farm = RaydiumFarmLedgerV3_2::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                    let reward_tokens_pending: Vec<Decimal> = farm
                        .reward_debts
                        .iter()
                        .map(|&debt| {
                            (Decimal::from(farm.deposited) - Decimal::from(debt))
                                .max(Decimal::ZERO)
                        })
                        .collect();

                    let user_farm_dooot = UFarmStateDooot {
                        time,
                        last_updated_slot: Some(Decimal::from(farm.state)),
                        farm_pubkey: acct.pubkey.to_string(),
                        user_pubkey: farm.owner.to_string(),
                        token_deposits: vec![Decimal::from(farm.deposited)],
                        reward_tokens_pending,
                        reward_tokens_complete: vec![Decimal::from(farm.reward_debts[0])],
                    };
                    let _ = tx.send(Dooot::UFarmState(user_farm_dooot));
                }
                _ => {
                    continue;
                }
            }
        }
        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "RayStaking"
    }
}
/// all these layouts taken from these links:
/// -> https://github.com/raydium-io/raydium-sdk/blob/master/src/farm/layout.ts
/// -> https://github.com/step-finance/step-common/blob/master/packages/farms/src/lib/info/raydium/layout.ts
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV3 {
    pub state: u64,             // 8 bytes
    pub nonce: u64,             // 8 bytes
    pub lp_vault: Pubkey,       // 32 bytes
    pub reward_vault: Pubkey,   // 32 bytes
    pub fee_owner: Pubkey,      // 32 bytes
    pub owner: Pubkey,          // 32 bytes
    pub fee_y: u64,             // 8 bytes
    pub fee_x: u64,             // 8 bytes
    pub total_reward: u64,      // 8 bytes
    pub per_share_reward: u128, // 16 bytes
    pub last_slot: u64,         // 8 bytes
    pub per_slot_reward: u64,   // 8 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV3_1 {
    pub state: u64,             // 8 bytes
    pub id: Pubkey,             // 32 bytes
    pub owner: Pubkey,          // 32 bytes
    pub deposited: u64,         // 8 bytes
    pub reward_debts: [u64; 1], // 8 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV3_2 {
    pub state: u64,               // 8 bytes
    pub id: Pubkey,               // 32 bytes
    pub owner: Pubkey,            // 32 bytes
    pub deposited: u64,           // 8 bytes
    pub reward_debts: [u128; 1],  // 16 bytes
    pub unused: u64,              // 8 bytes
    pub vote_locked_balance: u64, // 8 bytes
    pub padding: [u64; 15],       // 120 bytes
}

/// the layouts after this line belongs to:
/// Raydium Farm Staking -> 9KEPoZmtHUrBbhWN1v1KWLMkkvwY6WLtAVUCPRtRjP4z -> V5
/// Raydium Ecosystem Farms -> FarmqiPv5eAj3j1GMdMCMUGXqPUvmquZtMy86QH6rzhG -> V6
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV5 {
    pub state: u64,               // 8 bytes
    pub nonce: u64,               // 8 bytes
    pub pool_lp_token_account: Pubkey,         // 32 bytes
    pub pool_reward_token_account: Pubkey,   // 32 bytes
    pub total_reward_a: u64,      // 8 bytes
    pub per_share_reward_a: u128, // 16 bytes
    pub per_slot_reward_a: u64,   // 8 bytes
    pub option: u8,               // 1 byte
    pub padding: [u8; 7],         // 7 bytes (alignment)
    pub pool_reward_token_account_b: Pubkey,   // 32 bytes
    pub total_reward_b: u64,      // 8 bytes
    pub per_share_reward_b: u128, // 16 bytes
    pub per_slot_reward_b: u64,   // 8 bytes
    pub last_slot: u64,           // 8 bytes
    pub owner: Pubkey,        // 32 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV5_1 {
    pub state: u64,             // 8 bytes
    pub id: Pubkey,             // 32 bytes
    pub owner: Pubkey,          // 32 bytes
    pub deposited: u64,         // 8 bytes
    pub reward_debts: [u64; 2], // 16 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV5_2 {
    pub state: u64,              // 8 bytes
    pub id: Pubkey,              // 32 bytes
    pub owner: Pubkey,           // 32 bytes
    pub deposited: u64,          // 8 bytes
    pub reward_debts: [u128; 2], // 32 bytes
    pub padding: [u64; 17],      // 136 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV6 {
    pub unused: u64,                                      // 8 bytes
    pub state: u64,                                       // 8 bytes
    pub nonce: u64,                                       // 8 bytes
    pub valid_reward_token_num: u64,                      // 8 bytes
    pub reward_multiplier: u128,                          // 16 bytes
    pub reward_period_max: u64,                           // 8 bytes
    pub reward_period_min: u64,                           // 8 bytes
    pub reward_period_extend: u64,                        // 8 bytes
    pub lp_mint: Pubkey,                                  // 32 bytes
    pub lp_vault: Pubkey,                                 // 32 bytes
    pub reward_infos: [RaydiumFarmStateV6RewardInfo; 5], // 5 * 328 bytes
    pub creator: Pubkey,                                  // 32 bytes
    pub padding_1: Pubkey,                                // 32 bytes
    pub padding: [u64; 32],                               // 256 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV6_1 {
    pub unused: u64,             // 8 bytes
    pub state: u64,              // 8 bytes
    pub id: Pubkey,              // 32 bytes
    pub owner: Pubkey,           // 32 bytes
    pub deposited: u64,          // 8 bytes
    pub reward_debts: [u128; 5], // 80 bytes
    pub padding: [u64; 16],      // 128 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV6RewardInfo {
    pub reward_state: u64,            // 8 bytes
    pub reward_open_time: u64,        // 8 bytes
    pub reward_end_time: u64,         // 8 bytes
    pub reward_last_update_time: u64, // 8 bytes
    pub total_reward: u64,            // 8 bytes
    pub total_reward_emissioned: u64, // 8 bytes
    pub reward_claimed: u64,          // 8 bytes
    pub reward_per_second: u64,       // 8 bytes
    pub acc_reward_per_share: u128,   //16 bytes
    pub reward_vault: Pubkey,         //32 bytes
    pub reward_mint: Pubkey,          //32 bytes
    pub reward_sender: Pubkey,        //32 bytes
    pub reward_type: u64,             // 8 bytes
    pub padding: [u64; 15],           //120 bytes (15 * 8 bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransactionParserTrait;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    #[tokio::test]
    async fn invoke_test() {
        let cache = SimpleMemCache::new(None).await;
        let path = "./tests/ray_staking/ray.json";
        let message_json = fs::read_to_string(path).unwrap();
        let json_val: serde_json::Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumStaking;
        parser
            .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        println!("{:#?}", dooot);

        if let Dooot::GFarmState(farm_gstate) = &dooot[0] {
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_reward_rates = vec![Decimal::from(26112)];
            let expected_reward_tokens_per_token_stored =
                vec!["4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R".to_string()];

            assert_eq!(farm_gstate.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_gstate.reward_rates, expected_reward_rates);
            assert_eq!(
                farm_gstate.reward_tokens_per_token_stored,
                expected_reward_tokens_per_token_stored
            );
        } else {
            panic!("Expected a FarmGState dooot");
        }

        if let Dooot::UFarmState(farm_ustate_2) = &dooot[1] {
            let expected_farm_pubkey = "9ZrTtCBbZUFJUg9h1rJSbcx7jsysw7A6xc7PdbaqgtwS";
            let expected_user_pubkey = "3k6Xb2EG1PoZfDoiZaGLJcsHSQH594Uxva3ZsbUUVNLS";
            let expected_token_deposits = vec![Decimal::from(50167662)];
            let expected_reward_tokens_pending = vec![Decimal::from(0)];
            let expected_reward_tokens_complete = vec![Decimal::from(4474450458u64)];

            assert_eq!(farm_ustate_2.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_ustate_2.user_pubkey, expected_user_pubkey);
            assert_eq!(farm_ustate_2.token_deposits, expected_token_deposits);
            assert_eq!(
                farm_ustate_2.reward_tokens_pending,
                expected_reward_tokens_pending
            );
            assert_eq!(
                farm_ustate_2.reward_tokens_complete,
                expected_reward_tokens_complete
            );
        } else {
            panic!("Expected a FarmUState dooot");
        }
    }
}
