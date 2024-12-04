use std::sync::Arc;

use solana_sdk::pubkey::Pubkey;
use spl_token::solana_program::program_pack::Pack;

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use step_ingestooor_sdk::dooot::UFarmStateDooot;
use step_ingestooor_sdk::utils::util_fns::{
    convert_blocktime_to_micros, get_partially_decoded_variant,
};
use step_ingestooor_sdk::{
    dooot::{Dooot, FarmInfoDooot, FarmInfoUnderlyingMintVault, GFarmStateDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

pub const RAYDIUM_STAKING_PROGRAM_ID: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";
pub const RAY_TOKEN: &str = "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R";
pub struct RaydiumStaking;

// layouts taken from here https://github.com/step-finance/step-common/blob/master/packages/farms/src/lib/info/raydium/layout.ts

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
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        println!("RaydiumStaking invoked");
        let time = txn.get_block_time();

        for ix in txn.get_flattened_ixs() {
            let accts = txn
                .iter_accounts()
                .filter(|p| p.owner_program == Some(RAYDIUM_STAKING_PROGRAM_ID));

            for acct in accts {
                let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                    continue;
                };
                if part_dec.program_id != RAYDIUM_STAKING_PROGRAM_ID {
                    continue;
                }

                if let Some(data) = acct.unpack_post_datum()? {
                    if !acct.datum_changed {
                        continue;
                    }

                    let account_size = data.len();

                    let farm_layout = match account_size {
                        200 => RaydiumFarmLayout::V3(
                            RaydiumRealFarmStateLayoutV3::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                        ),
                        88 => RaydiumFarmLayout::V3_1(
                            RaydiumFarmLedgerLayoutV3_1::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                        ),
                        232 => RaydiumFarmLayout::V3_2(
                            RaydiumFarmLedgerLayoutV3_2::deserialize(&mut &data[..])
                                .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                        ),
                        _ => {
                            continue;
                        }
                    };

                    match farm_layout {
                        RaydiumFarmLayout::V3(result) => {
                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: RAY_TOKEN.to_string(),
                                    vault: result.lp_vault.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: RAY_TOKEN.to_string(),
                                    vault: result.reward_vault.to_string(),
                                }],
                            };
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let reward_rates = Decimal::from(result.per_slot_reward);
                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.last_slot)),
                                reward_rates: vec![reward_rates],
                                reward_tokens_per_token_stored: vec![Decimal::from(
                                    result.per_share_reward,
                                )],
                            };
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let total_reward = Decimal::from(result.total_reward);
                            let pool_reward_token_account_balance = txn
                                .get_post_token_account_balance(&result.reward_vault.to_string())?
                                .context("cannot get pool_reward_token_account_balance")?;
                            let claimed_rewards =
                                total_reward - Decimal::from(pool_reward_token_account_balance);

                            let pending_rewards = ((Decimal::from(result.per_share_reward)
                                * total_reward)
                                - claimed_rewards)
                                .max(Decimal::ZERO);

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(result.last_slot)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![total_reward],
                                reward_tokens_pending: vec![pending_rewards],
                                reward_tokens_complete: vec![claimed_rewards.max(Decimal::ZERO)],
                            };
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V3_1(result) => {
                            let reward_rate = if result.reward_debts.is_empty() {
                                Decimal::ZERO
                            } else {
                                result
                                    .reward_debts
                                    .iter()
                                    .map(|&debt| Decimal::from(debt))
                                    .sum::<Decimal>()
                            };
                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: None,
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: vec![Decimal::from(
                                    result.reward_debts[0],
                                )],
                            };
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_debt = Decimal::from(result.reward_debts[0]);
                            let deposited = Decimal::from(result.deposited);

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None,
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![deposited],
                                reward_tokens_pending: vec![
                                    (deposited - reward_debt).max(Decimal::ZERO)
                                ],
                                reward_tokens_complete: vec![reward_debt],
                            };
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V3_2(result) => {
                            let reward_rate = if result.reward_debts.is_empty() {
                                Decimal::ZERO
                            } else {
                                Decimal::from(result.reward_debts[0])
                            };

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.state)),
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: vec![Decimal::from(
                                    result.reward_debts[0],
                                )],
                            };
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_tokens_pending: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| {
                                    (Decimal::from(result.deposited) - Decimal::from(debt))
                                        .max(Decimal::ZERO)
                                })
                                .collect();

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(result.state)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![Decimal::from(result.deposited)],
                                reward_tokens_pending,
                                reward_tokens_complete: vec![Decimal::from(result.reward_debts[0])],
                            };
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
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
    ) -> Result<()> {
        let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let raydium_pk = RAYDIUM_STAKING_PROGRAM_ID.parse::<Pubkey>()?;
        let raydium_accts_iter = acct_provider.program_accounts(raydium_pk, None);

        for acct in raydium_accts_iter {
            let data = acct.account.data();
            let account_size = acct.account.data().len();
            let lp_vault = "8tnpAECxAT9nHBqR1Ba494Ar5dQMPGhL31MmPJz1zZvY";
            let mut lp_vault_balance: Option<Decimal> = None;
            let reward_vault = "BihEG2r7hYax6EherbRmuLLrySBuSXx4PYGd9gAsktKY";
            let mut reward_vault_balance: Option<Decimal> = None;

            if acct.pubkey.to_string() == lp_vault {
                if let Ok(balance_data) = spl_token::state::Account::unpack(acct.account.data()) {
                    lp_vault_balance = Some(Decimal::from(balance_data.amount));
                    println!("lp_vault_balance: {:#?}", lp_vault_balance);
                } else {
                    return Err(anyhow!("failed to parse account data"));
                }
            }
            if acct.pubkey.to_string() == reward_vault {
                if let Ok(balance_data) = spl_token::state::Account::unpack(acct.account.data()) {
                    reward_vault_balance = Some(Decimal::from(balance_data.amount));
                    println!("lp_vault_balance: {:#?}", lp_vault_balance);
                } else {
                    return Err(anyhow!("failed to parse account data"));
                }
            }

            let farm_layout = match account_size {
                200 => RaydiumFarmLayout::V3(
                    RaydiumRealFarmStateLayoutV3::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                ),
                88 => RaydiumFarmLayout::V3_1(
                    RaydiumFarmLedgerLayoutV3_1::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                ),
                232 => RaydiumFarmLayout::V3_2(
                    RaydiumFarmLedgerLayoutV3_2::deserialize(&mut &data[..])
                        .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                ),

                _ => {
                    continue;
                }
            };

            match farm_layout {
                RaydiumFarmLayout::V3(result) => {
                    let farm_info_dooot = FarmInfoDooot {
                        farm_pubkey: acct.pubkey.to_string(),
                        program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                        deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                            mint: RAY_TOKEN.to_string(),
                            vault: result.lp_vault.to_string(),
                        }],
                        reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                            mint: RAY_TOKEN.to_string(),
                            vault: result.reward_vault.to_string(),
                        }],
                    };
                    let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));

                    let reward_rates = Decimal::from(result.per_slot_reward);
                    let global_farm_dooot = GFarmStateDooot {
                        time,
                        farm_pubkey: acct.pubkey.to_string(),
                        last_updated_slot: Some(Decimal::from(result.last_slot)),
                        reward_rates: vec![reward_rates],
                        reward_tokens_per_token_stored: vec![Decimal::from(
                            result.per_share_reward,
                        )],
                    };
                    let _ = tx.send(Dooot::FarmGState(global_farm_dooot));

                    let total_reward = Decimal::from(result.total_reward);

                    let claimed_rewards =
                        total_reward - reward_vault_balance.unwrap_or(Decimal::ZERO);

                    let pending_rewards = ((Decimal::from(result.per_share_reward) * total_reward)
                        - claimed_rewards)
                        .max(Decimal::ZERO);

                    let user_farm_dooot = UFarmStateDooot {
                        time,
                        last_updated_slot: Some(Decimal::from(result.last_slot)),
                        farm_pubkey: acct.pubkey.to_string(),
                        user_pubkey: result.owner.to_string(),
                        token_deposits: vec![total_reward],
                        reward_tokens_pending: vec![pending_rewards],
                        reward_tokens_complete: vec![claimed_rewards.max(Decimal::ZERO)],
                    };
                    // println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                    let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
                }
                RaydiumFarmLayout::V3_1(result) => {
                    let reward_rate = if result.reward_debts.is_empty() {
                        Decimal::ZERO
                    } else {
                        result
                            .reward_debts
                            .iter()
                            .map(|&debt| Decimal::from(debt))
                            .sum::<Decimal>()
                    };
                    let global_farm_dooot = GFarmStateDooot {
                        time,
                        farm_pubkey: acct.pubkey.to_string(),
                        last_updated_slot: None,
                        reward_rates: vec![reward_rate],
                        reward_tokens_per_token_stored: vec![Decimal::from(result.reward_debts[0])],
                    };
                    // println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                    let _ = tx.send(Dooot::FarmGState(global_farm_dooot));

                    let reward_debt = Decimal::from(result.reward_debts[0]);
                    let deposited = Decimal::from(result.deposited);

                    let user_farm_dooot = UFarmStateDooot {
                        time,
                        last_updated_slot: None,
                        farm_pubkey: acct.pubkey.to_string(),
                        user_pubkey: result.owner.to_string(),
                        token_deposits: vec![deposited],
                        reward_tokens_pending: vec![(deposited - reward_debt).max(Decimal::ZERO)],
                        reward_tokens_complete: vec![reward_debt],
                    };
                    // println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                    let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
                }
                RaydiumFarmLayout::V3_2(result) => {
                    let reward_rate = if result.reward_debts.is_empty() {
                        Decimal::ZERO
                    } else {
                        Decimal::from(result.reward_debts[0])
                    };

                    let global_farm_dooot = GFarmStateDooot {
                        time,
                        farm_pubkey: acct.pubkey.to_string(),
                        last_updated_slot: Some(Decimal::from(result.state)),
                        reward_rates: vec![reward_rate],
                        reward_tokens_per_token_stored: vec![Decimal::from(result.reward_debts[0])],
                    };
                    // println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                    let _ = tx.send(Dooot::FarmGState(global_farm_dooot));

                    let reward_tokens_pending: Vec<Decimal> = result
                        .reward_debts
                        .iter()
                        .map(|&debt| {
                            (Decimal::from(result.deposited) - Decimal::from(debt))
                                .max(Decimal::ZERO)
                        })
                        .collect();

                    let user_farm_dooot = UFarmStateDooot {
                        time,
                        last_updated_slot: Some(Decimal::from(result.state)),
                        farm_pubkey: acct.pubkey.to_string(),
                        user_pubkey: result.owner.to_string(),
                        token_deposits: vec![Decimal::from(result.deposited)],
                        reward_tokens_pending,
                        reward_tokens_complete: vec![Decimal::from(result.reward_debts[0])],
                    };
                    // println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                    let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
                }
            }
        }
        Ok(())
    }
    fn get_name(&self) -> &'static str {
        "RayStaking"
    }
}
// all these layouts taken from this link -> https://github.com/raydium-io/raydium-sdk/blob/master/src/farm/layout.ts
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumRealFarmStateLayoutV3 {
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
pub struct RaydiumFarmLedgerLayoutV3_1 {
    pub state: u64,             // 8 bytes
    pub id: Pubkey,             // 32 bytes
    pub owner: Pubkey,          // 32 bytes
    pub deposited: u64,         // 8 bytes
    pub reward_debts: [u64; 1], // 8 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerLayoutV3_2 {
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
pub struct RaydiumFarmLayoutV5 {
    pub state: u64,                          // 8 bytes
    pub nonce: u64,                          // 8 bytes
    pub pool_lp_token_account: Pubkey,       // 32 bytes
    pub pool_reward_token_account: Pubkey,   // 32 bytes
    pub total_reward: u64,                   // 8 bytes
    pub per_share: u128,                     // 16 bytes
    pub per_block: u64,                      // 8 bytes
    pub option: u8,                          // 1 byte
    pub padding1: [u8; 7],                   // 7 bytes (to align)
    pub pool_reward_token_account_b: Pubkey, // 32 bytes
    pub total_reward_b: u64,                 // 8 bytes
    pub per_share_b: u128,                   // 16 bytes
    pub per_block_b: u64,                    // 8 bytes
    pub last_block: u64,                     // 8 bytes
    pub owner: Pubkey,                       // 32 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumRealFarmStateLayoutV5 {
    pub state: u64,               // 8 bytes
    pub nonce: u64,               // 8 bytes
    pub lp_vault: Pubkey,         // 32 bytes
    pub reward_vault_a: Pubkey,   // 32 bytes
    pub total_reward_a: u64,      // 8 bytes
    pub per_share_reward_a: u128, // 16 bytes
    pub per_slot_reward_a: u64,   // 8 bytes
    pub option: u8,               // 1 byte
    pub padding: [u8; 7],         // 7 bytes (alignment)
    pub reward_vault_b: Pubkey,   // 32 bytes
    pub total_reward_b: u64,      // 8 bytes
    pub per_share_reward_b: u128, // 16 bytes
    pub per_slot_reward_b: u64,   // 8 bytes
    pub last_slot: u64,           // 8 bytes
    pub padding_3: Pubkey,        // 32 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerLayoutV5_1 {
    pub state: u64,             // 8 bytes
    pub id: Pubkey,             // 32 bytes
    pub owner: Pubkey,          // 32 bytes
    pub deposited: u64,         // 8 bytes
    pub reward_debts: [u64; 2], // 16 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerLayoutV5_2 {
    pub state: u64,              // 8 bytes
    pub id: Pubkey,              // 32 bytes
    pub owner: Pubkey,           // 32 bytes
    pub deposited: u64,          // 8 bytes
    pub reward_debts: [u128; 2], // 32 bytes
    pub padding: [u64; 17],      // 136 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumRealFarmStateLayoutV6 {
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
    pub reward_infos: [RaydiumFarmLayoutV6RewardInfo; 5], // 5 * 328 bytes
    pub creator: Pubkey,                                  // 32 bytes
    pub padding_1: Pubkey,                                // 32 bytes
    pub padding: [u64; 32],                               // 256 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLayoutV6 {
    pub version: u64,                                     // 8 bytes
    pub state: u64,                                       // 8 bytes
    pub nonce: u64,                                       // 8 bytes
    pub valid_reward_token_num: u64,                      // 8 bytes
    pub reward_multiplier: u128,                          //16 bytes
    pub reward_period_max: u64,                           // 8 bytes
    pub reward_period_min: u64,                           // 8 bytes
    pub reward_period_extend: u64,                        // 8 bytes
    pub lp_mint: Pubkey,                                  //32 bytes
    pub lp_vault: Pubkey,                                 //32 bytes
    pub reward_infos: [RaydiumFarmLayoutV6RewardInfo; 5], //5 * 304 bytes
    pub creator: Pubkey,                                  //32 bytes
    pub unknown_key: Pubkey,                              //32 bytes
    pub padding: [u64; 32],                               //256 bytes (32 * 8 bytes)
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLedgerLayoutV6_1 {
    pub unused: u64,             // 8 bytes
    pub state: u64,              // 8 bytes
    pub id: Pubkey,              // 32 bytes
    pub owner: Pubkey,           // 32 bytes
    pub deposited: u64,          // 8 bytes
    pub reward_debts: [u128; 5], // 80 bytes
    pub padding: [u64; 16],      // 128 bytes
}
#[derive(Debug, BorshDeserialize, BorshSerialize)]
pub struct RaydiumFarmLayoutV6RewardInfo {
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
#[derive(Debug)]
pub enum RaydiumFarmLayout {
    V3(RaydiumRealFarmStateLayoutV3),
    V3_1(RaydiumFarmLedgerLayoutV3_1),
    V3_2(RaydiumFarmLedgerLayoutV3_2),
    // V5(RaydiumFarmLayoutV5),
    // V5_1(RaydiumFarmLedgerLayoutV5_1),
    // V5_2(RaydiumFarmLedgerLayoutV5_2),
    // V6(Box<RaydiumFarmLayoutV6>),
    // V6_1(RaydiumFarmLedgerLayoutV6_1),
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransactionParserTrait;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    #[tokio::test]
    async fn invoke_test() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));
        let path = "./tests/ray_staking/ray.json";
        let message_json = fs::read_to_string(path).unwrap();
        let json_val: serde_json::Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooot = vec![];
        let parser = RaydiumStaking;
        parser
            .invoke(
                &decoded_txn,
                &mut dooot,
                cache.clone(),
                rpc.clone(),
                &step_utils,
            )
            .await
            .unwrap();
        println!("{:#?}", dooot);

        if let Dooot::FarmInfo(farm_info) = &dooot[0] {
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_program_pubkey = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";

            assert_eq!(farm_info.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_info.program_pubkey, expected_program_pubkey);
            assert_eq!(
                farm_info.deposit_token_vaults[0].mint,
                "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R"
            );
            assert_eq!(
                farm_info.deposit_token_vaults[0].vault,
                "8tnpAECxAT9nHBqR1Ba494Ar5dQMPGhL31MmPJz1zZvY"
            );
            assert_eq!(
                farm_info.reward_token_vaults[0].mint,
                "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R"
            );
            assert_eq!(
                farm_info.reward_token_vaults[0].vault,
                "BihEG2r7hYax6EherbRmuLLrySBuSXx4PYGd9gAsktKY"
            );
        } else {
            panic!("Expected a FarmInfo dooot");
        }

        if let Dooot::FarmGState(farm_gstate) = &dooot[1] {
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_reward_rates = vec![Decimal::from(26112)];
            let expected_reward_tokens_per_token_stored = vec![Decimal::from(89189933890u64)];

            assert_eq!(farm_gstate.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_gstate.reward_rates, expected_reward_rates);
            assert_eq!(
                farm_gstate.reward_tokens_per_token_stored,
                expected_reward_tokens_per_token_stored
            );
        } else {
            panic!("Expected a FarmGState dooot");
        }

        if let Dooot::FarmUState(farm_ustate) = &dooot[2] {
            let expected_farm_pubkey = "4EwbZo8BZXP5313z5A2H11MRBP15M5n6YxfmkjXESKAW";
            let expected_user_pubkey = "G1Y1oLPnHnndErCydT1GVGLiMuB51THQiRfrDVCH4Hsx";
            let expected_token_deposits = vec![Decimal::from(9511933049184u64)];
            let expected_reward_tokens_pending = vec![Decimal::from(848368679814229927389533u128)];
            let expected_reward_tokens_complete = vec![Decimal::from(8597151056227u64)];

            assert_eq!(farm_ustate.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_ustate.user_pubkey, expected_user_pubkey);
            assert_eq!(farm_ustate.token_deposits, expected_token_deposits);
            assert_eq!(
                farm_ustate.reward_tokens_pending,
                expected_reward_tokens_pending
            );
            assert_eq!(
                farm_ustate.reward_tokens_complete,
                expected_reward_tokens_complete
            );
        } else {
            panic!("Expected a FarmUState dooot");
        }

        if let Dooot::FarmGState(farm_gstate_2) = &dooot[3] {
            let expected_farm_pubkey = "9ZrTtCBbZUFJUg9h1rJSbcx7jsysw7A6xc7PdbaqgtwS";
            let expected_reward_rates = vec![Decimal::from(4474450458u64)];
            let expected_reward_tokens_per_token_stored = vec![Decimal::from(4474450458u64)];

            assert_eq!(farm_gstate_2.farm_pubkey, expected_farm_pubkey);
            assert_eq!(farm_gstate_2.reward_rates, expected_reward_rates);
            assert_eq!(
                farm_gstate_2.reward_tokens_per_token_stored,
                expected_reward_tokens_per_token_stored
            );
        } else {
            panic!("Expected a FarmGState dooot");
        }

        if let Dooot::FarmUState(farm_ustate_2) = &dooot[4] {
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
