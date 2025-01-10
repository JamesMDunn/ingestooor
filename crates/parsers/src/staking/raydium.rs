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

pub const RAYDIUM_STAKING_PROGRAM_ID: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q"; //v3
pub const RAYDIUM_FARM_STAKING_PROGRAM_ID: &str = "9KEPoZmtHUrBbhWN1v1KWLMkkvwY6WLtAVUCPRtRjP4z"; //v5
pub const RAYDIUM_ECOSYSTEM_FARMS_STAKING_PROGRAM_ID: &str =
    "FarmqiPv5eAj3j1GMdMCMUGXqPUvmquZtMy86QH6rzhG"; // V6
pub const RAY_TOKEN: &str = "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R";
pub struct RaydiumStaking;

#[async_trait]
impl TransactionParserTrait for RaydiumStaking {
    fn get_name(&self) -> &'static str {
        "RaydiumStaking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(RAYDIUM_STAKING_PROGRAM_ID.into()),
            TransactionParserFilter::ProgramId(RAYDIUM_FARM_STAKING_PROGRAM_ID.into()),
            TransactionParserFilter::ProgramId(RAYDIUM_ECOSYSTEM_FARMS_STAKING_PROGRAM_ID.into()),
        ]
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

                        if was_created {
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
                            dooot.push(Dooot::FarmInfo(farm_info));
                        }
                        let global_farm_dooot = GFarmStateDooot {
                            time,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated_slot: Some(Decimal::from(farm.last_slot)),
                            reward_rates: vec![Decimal::from(farm.per_slot_reward)],
                            reward_tokens_per_token_stored: vec![farm.per_share_reward.to_string()],
                        };
                        dooot.push(Dooot::GFarmState(global_farm_dooot));
                    }
                    88 => {
                        let farm = RaydiumFarmLedgerV3_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![Decimal::from(farm.reward_debts[0])],
                            reward_tokens_complete: vec![],
                        };
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    232 => {
                        let farm = RaydiumFarmLedgerV3_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;

                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![Decimal::from(farm.reward_debts[0])],
                            reward_tokens_complete: vec![],
                        };
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    //V5_1
                    96 => {
                        let farm = RaydiumFarmLedgerV5_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V5
                    224 => {
                        let farm = RaydiumFarmLedgerV5_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V5_2
                    248 => {
                        let farm = RaydiumFarmLedgerV5_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V6_1
                    296 => {
                        let farm = RaydiumFarmLedgerV6_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                                Decimal::from(farm.reward_debts[2]),
                                Decimal::from(farm.reward_debts[3]),
                                Decimal::from(farm.reward_debts[4]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        dooot.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V6
                    1984 => {
                        let farm = RaydiumFarmStateV6::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.lp_vault.to_string(),
                            user_pubkey: farm.creator.to_string(),
                            token_deposits: vec![Decimal::from(farm.valid_reward_token_num)], //todo: check this
                            reward_tokens_pending: vec![Decimal::from(
                                farm.reward_infos[0].total_reward,
                            )], //todo: check this
                            reward_tokens_complete: vec![Decimal::from(
                                farm.reward_infos[0].reward_claimed,
                            )],
                        };
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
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
        let program_ids = vec![
            // RAYDIUM_STAKING_PROGRAM_ID.parse::<Pubkey>()?,
            RAYDIUM_FARM_STAKING_PROGRAM_ID.parse::<Pubkey>()?,
            // RAYDIUM_ECOSYSTEM_FARMS_STAKING_PROGRAM_ID.parse::<Pubkey>()?,
        ];
        for program_id in program_ids {
            let raydium_accts_iter = acct_provider.program_accounts(program_id, None);

            for acct in raydium_accts_iter {
                let data = acct.account.data();
                let account_size = data.len();
                if data[0..40] == [0; 40] {
                    continue;
                }

                println!(
                    "Accoutn size : {:?}, of the account : {:?}",
                    account_size, acct.pubkey
                );
                let mut gstate_dooots = vec![];
                let mut user_dooots = vec![];

                match account_size {
                    200 => {
                        let farm = RaydiumFarmStateV3::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let farm_info = Dooot::FarmInfo(FarmInfoDooot {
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
                        });

                        gstate_dooots.push(farm_info);

                        let global_farm_dooot = Dooot::GFarmState(GFarmStateDooot {
                            time,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated_slot: Some(Decimal::from(farm.last_slot)),
                            reward_rates: vec![Decimal::from(farm.per_slot_reward)],
                            reward_tokens_per_token_stored: vec![farm.per_share_reward.to_string()],
                        });

                        gstate_dooots.push(global_farm_dooot);
                    }
                    88 => {
                        let farm = RaydiumFarmLedgerV3_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = Dooot::UFarmState(UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![Decimal::from(farm.reward_debts[0])],
                            reward_tokens_complete: vec![],
                        });

                        user_dooots.push(user_farm_dooot);
                    }
                    232 => {
                        let farm = RaydiumFarmLedgerV3_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = Dooot::UFarmState(UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![Decimal::from(farm.reward_debts[0])],
                            reward_tokens_complete: vec![],
                        });

                        user_dooots.push(user_farm_dooot);
                    }
                    //V5_1
                    96 => {
                        let farm = RaydiumFarmLedgerV5_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("RaydiumFarmLedgerV5_1");
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        user_dooots.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V5
                    224 => {
                        let farm = RaydiumFarmLedgerV5_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("RaydiumFarmLedgerV5_2");
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        user_dooots.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V5_2
                    248 => {
                        let farm = RaydiumFarmLedgerV5_2::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("RaydiumFarmLedgerV5_2");
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        user_dooots.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V6_1
                    296 => {
                        let farm = RaydiumFarmLedgerV6_1::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            token_deposits: vec![Decimal::from(farm.deposited)],
                            reward_tokens_pending: vec![
                                Decimal::from(farm.reward_debts[0]),
                                Decimal::from(farm.reward_debts[1]),
                                Decimal::from(farm.reward_debts[2]),
                                Decimal::from(farm.reward_debts[3]),
                                Decimal::from(farm.reward_debts[4]),
                            ],
                            reward_tokens_complete: vec![],
                        };
                        println!("RaydiumFarmLedgerV6_1");
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        user_dooots.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    // V6
                    1984 => {
                        let farm = RaydiumFarmStateV6::deserialize(&mut &data[..])
                            .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?;
                        let user_farm_dooot = UFarmStateDooot {
                            time,
                            last_updated_slot: Some(Decimal::from(farm.state)),
                            farm_pubkey: farm.lp_vault.to_string(),
                            user_pubkey: farm.creator.to_string(),
                            token_deposits: vec![Decimal::from(farm.valid_reward_token_num)], //todo: check this
                            reward_tokens_pending: vec![Decimal::from(
                                farm.reward_infos[0].total_reward,
                            )], //todo: check this
                            reward_tokens_complete: vec![Decimal::from(
                                farm.reward_infos[0].reward_claimed,
                            )],
                        };
                        println!("RaydiumFarmStateV6");
                        println!("{:#?}", user_farm_dooot);
                        println!("{:#?}", farm);
                        user_dooots.push(Dooot::UFarmState(user_farm_dooot));
                    }
                    _ => {
                        continue;
                    }
                }

                for dooot in gstate_dooots {
                    tx.send(dooot)?;
                }

                for dooot in user_dooots {
                    tx.send(dooot)?;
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
    pub state: u64,
    pub nonce: u64,
    pub lp_vault: Pubkey,
    pub reward_vault: Pubkey,
    pub fee_owner: Pubkey,
    pub owner: Pubkey,
    pub fee_y: u64,
    pub fee_x: u64,
    pub total_reward: u64,
    pub per_share_reward: u128,
    pub last_slot: u64,
    pub per_slot_reward: u64,
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV3_1 {
    pub state: u64,
    pub id: Pubkey,
    pub owner: Pubkey,
    pub deposited: u64,
    pub reward_debts: [u64; 1],
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV3_2 {
    pub state: u64,
    pub id: Pubkey,
    pub owner: Pubkey,
    pub deposited: u64,
    pub reward_debts: [u128; 1],
    pub unused: u64,
    pub vote_locked_balance: u64,
    pub padding: [u64; 15],
}

/// the layouts after this line belongs to:
/// Raydium Farm Staking -> 9KEPoZmtHUrBbhWN1v1KWLMkkvwY6WLtAVUCPRtRjP4z -> V5
/// Raydium Ecosystem Farms -> FarmqiPv5eAj3j1GMdMCMUGXqPUvmquZtMy86QH6rzhG -> V6
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV5 {
    pub state: u64,
    pub nonce: u64,
    pub pool_lp_token_account: Pubkey,
    pub pool_reward_token_account: Pubkey,
    pub total_reward_a: u64,
    pub per_share_reward_a: u128,
    pub per_slot_reward_a: u64,
    pub option: u8,
    pub padding: [u8; 7],
    pub pool_reward_token_account_b: Pubkey,
    pub total_reward_b: u64,
    pub per_share_reward_b: u128,
    pub per_slot_reward_b: u64,
    pub last_slot: u64,
    pub owner: Pubkey,
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV5_1 {
    pub state: u64,
    pub id: Pubkey,
    pub owner: Pubkey,
    pub deposited: u64,
    pub reward_debts: [u64; 2],
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV5_2 {
    pub state: u64,
    pub id: Pubkey,
    pub owner: Pubkey,
    pub deposited: u64,
    pub reward_debts: [u128; 2],
    pub padding: [u64; 17],
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV6 {
    pub unused: u64,
    pub state: u64,
    pub nonce: u64,
    pub valid_reward_token_num: u64,
    pub reward_multiplier: u128,
    pub reward_period_max: u64,
    pub reward_period_min: u64,
    pub reward_period_extend: u64,
    pub lp_mint: Pubkey,
    pub lp_vault: Pubkey,
    pub reward_infos: [RaydiumFarmStateV6RewardInfo; 5],
    pub creator: Pubkey,
    pub padding_1: Pubkey,
    pub padding: [u64; 32],
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerV6_1 {
    pub unused: u64,
    pub state: u64,
    pub id: Pubkey,
    pub owner: Pubkey,
    pub deposited: u64,
    pub reward_debts: [u128; 5],
    pub padding: [u64; 16],
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmStateV6RewardInfo {
    pub reward_state: u64,
    pub reward_open_time: u64,
    pub reward_end_time: u64,
    pub reward_last_update_time: u64,
    pub total_reward: u64,
    pub total_reward_emissioned: u64,
    pub reward_claimed: u64,
    pub reward_per_second: u64,
    pub acc_reward_per_share: u128,
    pub reward_vault: Pubkey,
    pub reward_mint: Pubkey,
    pub reward_sender: Pubkey,
    pub reward_type: u64,
    pub padding: [u64; 15],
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
        // println!("{:#?}", dooot);

        if let Dooot::GFarmState(farm_gstate) = &dooot[0] {
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_reward_rates = vec![Decimal::from(26112)];
            let expected_reward_tokens_per_token_stored = vec!["89189933890".to_string()];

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
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_user_pubkey = "3k6Xb2EG1PoZfDoiZaGLJcsHSQH594Uxva3ZsbUUVNLS";
            let expected_token_deposits = vec![Decimal::from(50167662)];
            let expected_reward_tokens_pending = vec![Decimal::from(4474450458u64)];
            let expected_reward_tokens_complete = vec![];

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
