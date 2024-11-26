use std::sync::Arc;

use solana_sdk::pubkey::Pubkey;
use std::convert::TryInto;

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use step_ingestooor_sdk::dooot::UFarmStateDooot;
use step_ingestooor_sdk::trait_defs::pod_types::RefFromByteRef;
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
                println!("part_dec {:?}", &part_dec);

                let instruction_len = part_dec.accounts.len();

                // instruction match type and set relevant account indices
                let (vault_lp_token_index, dest_reward_a_index, dest_reward_b_index) =
                    match instruction_len {
                        // deposit: 9 accounts
                        9 => (5, 6, None),

                        // depositV2: 11 accounts
                        11 => (5, 6, Some(8)),

                        // Withdraw: 8 accounts
                        8 => (5, 6, None),

                        // withdrawV2: 10 accounts
                        10 => (5, 6, Some(8)),

                        _ => {
                            continue;
                        }
                    };

                let Some(data) = acct.unpack_post_datum()? else {
                    continue;
                };

                if !acct.datum_changed {
                    continue;
                }

                let was_created = acct.pre_datum.is_none();

                let farm_layout = RaydiumStaking::parse_raydium_farm_layout(&data)?;

                let vault_lp_token_data_amount = match txn.get_post_token_account_balance(
                    &part_dec.accounts[vault_lp_token_index].to_string(),
                ) {
                    Ok(Some(amount)) => amount,
                    Ok(None) => 0,
                    Err(_) => 0,
                };

                let dest_reward_a_data_amount = match txn.get_post_token_account_balance(
                    &part_dec.accounts[dest_reward_a_index].to_string(),
                ) {
                    Ok(Some(amount)) => amount,
                    Ok(None) => 0,
                    Err(_) => 0,
                };

                let dest_reward_b_data_amount = dest_reward_b_index
                    .and_then(|index| {
                        txn.get_post_token_account_balance(&part_dec.accounts[index].to_string())
                            .ok()
                    })
                    .flatten()
                    .unwrap_or(0);

                match farm_layout {
                    RaydiumFarmLayout::V3(ref result) => {
                        if was_created {
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_lp_token_account)?
                                .mint;
                            let reward_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_reward_token_account)?
                                .mint;

                            let farm_dooot = Dooot::FarmInfo(FarmInfoDooot {
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.pool_lp_token_account.clone(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: reward_token_mint,
                                    vault: result.pool_reward_token_account.clone(),
                                }],
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.into(),
                            });
                            println!("V3 farm_dooot: {:#?}", farm_dooot);
                            dooot.push(farm_dooot);
                        }

                        let token_deposits = vec![Decimal::from(vault_lp_token_data_amount)];
                        let reward_tokens_complete = vec![Decimal::from(dest_reward_a_data_amount)];
                        let reward_tokens_pending = {
                            let user_staked_amount = Decimal::from(vault_lp_token_data_amount);
                            let reward_per_share_net = Decimal::from(result.reward_per_share_net);
                            let claimed_rewards = reward_tokens_complete.iter().sum::<Decimal>();

                            vec![
                                (reward_per_share_net * user_staked_amount - claimed_rewards)
                                    .max(Decimal::ZERO),
                            ]
                        };

                        let user_farm_dooot = Dooot::FarmUState(UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: acct.pubkey.to_string(),
                            user_pubkey: result.owner.clone(),
                            token_deposits,
                            reward_tokens_pending,
                            reward_tokens_complete,
                        });
                        println!("V3 user_farm_dooot: {:#?}", user_farm_dooot);
                        dooot.push(user_farm_dooot);

                        let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
                            time,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated_slot: Some(Decimal::from(result.last_block)),
                            reward_rates: vec![Decimal::from(result.reward_per_block)],
                            reward_tokens_per_token_stored: vec![Decimal::from(
                                result.reward_per_share_net,
                            )],
                        });
                        println!("V3 global_farm_dooot: {:#?}", global_farm_dooot);
                        dooot.push(global_farm_dooot);
                    }
                    RaydiumFarmLayout::V5(ref result) => {
                        println!("V5 result: {:#?}", result);
                        if was_created {
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_lp_token_account)?
                                .mint;
                            let reward_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_reward_token_account)?
                                .mint;
                            let reward_token_mint_b = txn
                                .get_token_account_data_by_key(&result.pool_reward_token_account_b)?
                                .mint;

                            let farm_dooot = Dooot::FarmInfo(FarmInfoDooot {
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.pool_lp_token_account.clone(),
                                }],
                                reward_token_vaults: vec![
                                    FarmInfoUnderlyingMintVault {
                                        mint: reward_token_mint,
                                        vault: result.pool_reward_token_account.clone(),
                                    },
                                    FarmInfoUnderlyingMintVault {
                                        mint: reward_token_mint_b,
                                        vault: result.pool_reward_token_account_b.clone(),
                                    },
                                ],
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.into(),
                            });
                            println!("V5 farm_dooot: {:#?}", farm_dooot);
                            dooot.push(farm_dooot);
                        }

                        let token_deposits = vec![Decimal::from(vault_lp_token_data_amount)];
                        let reward_tokens_complete = vec![
                            Decimal::from(dest_reward_a_data_amount),
                            Decimal::from(dest_reward_b_data_amount),
                        ];
                        let reward_tokens_pending = {
                            let user_staked_amount = Decimal::from(vault_lp_token_data_amount);
                            let reward_per_share_net_a = Decimal::from(result.per_share);
                            let reward_per_share_net_b = Decimal::from(result.per_share_b);

                            vec![
                                (reward_per_share_net_a * user_staked_amount
                                    - Decimal::from(dest_reward_a_data_amount))
                                .max(Decimal::ZERO),
                                (reward_per_share_net_b * user_staked_amount
                                    - Decimal::from(dest_reward_b_data_amount))
                                .max(Decimal::ZERO),
                            ]
                        };

                        let user_farm_dooot = Dooot::FarmUState(UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: acct.pubkey.to_string(),
                            user_pubkey: result.owner.clone(),
                            token_deposits,
                            reward_tokens_pending,
                            reward_tokens_complete,
                        });
                        println!("V5 user_farm_dooot: {:#?}", user_farm_dooot);
                        dooot.push(user_farm_dooot);

                        let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
                            time,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated_slot: Some(Decimal::from(result.last_block)),
                            reward_rates: vec![result.per_block.into(), result.per_block_b.into()],
                            reward_tokens_per_token_stored: vec![
                                result.per_share.into(),
                                result.per_share_b.into(),
                            ],
                        });
                        println!("V5 global_farm_dooot: {:#?}", global_farm_dooot);
                        dooot.push(global_farm_dooot);
                    }
                    RaydiumFarmLayout::V6(ref result) => {
                        println!("V6 result: {:#?}", result);
                        if was_created {
                            let farm_dooot = Dooot::FarmInfo(FarmInfoDooot {
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: result.lp_mint.clone(),
                                    vault: result.lp_vault.clone(),
                                }],
                                reward_token_vaults: result
                                    .reward_infos
                                    .iter()
                                    .filter(|info| info.reward_state != 0) // Only include active rewards
                                    .map(|info| FarmInfoUnderlyingMintVault {
                                        mint: info.reward_mint.clone(),
                                        vault: info.reward_vault.clone(),
                                    })
                                    .collect(),
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.into(),
                            });
                            println!("V6 farm_dooot: {:#?}", farm_dooot);
                            dooot.push(farm_dooot);
                        }

                        let vault_lp_token_data_amount =
                            match txn.get_post_token_account_balance(&result.lp_vault) {
                                Ok(Some(amount)) => amount,
                                Ok(None) => 0,
                                Err(_) => 0,
                            };

                        let reward_tokens_complete = result
                            .reward_infos
                            .iter()
                            .map(|info| {
                                txn.get_post_token_account_balance(&info.reward_vault)
                                    .unwrap_or_else(|_| Some(0))
                                    .unwrap_or(0)
                            })
                            .collect::<Vec<_>>();

                        let token_deposits = vec![Decimal::from(vault_lp_token_data_amount)];
                        let reward_tokens_pending = result
                            .reward_infos
                            .iter()
                            .zip(&reward_tokens_complete)
                            .map(|(info, complete)| {
                                let user_staked_amount = Decimal::from(vault_lp_token_data_amount);
                                let acc_reward_per_share = Decimal::from(info.acc_reward_per_share);
                                let claimed_rewards = Decimal::from(*complete);

                                (acc_reward_per_share * user_staked_amount - claimed_rewards)
                                    .max(Decimal::ZERO)
                            })
                            .collect::<Vec<_>>();

                        let reward_tokens_complete_decimals = reward_tokens_complete
                            .into_iter()
                            .map(Decimal::from)
                            .collect::<Vec<_>>();

                        let user_farm_dooot = Dooot::FarmUState(UFarmStateDooot {
                            time,
                            last_updated_slot: None,
                            farm_pubkey: acct.pubkey.to_string(),
                            user_pubkey: result.creator.clone(),
                            token_deposits,
                            reward_tokens_pending,
                            reward_tokens_complete: reward_tokens_complete_decimals,
                        });
                        println!("V6 user_farm_dooot: {:#?}", user_farm_dooot);
                        dooot.push(user_farm_dooot);

                        let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
                            time,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated_slot: Some(Decimal::from(
                                result.reward_infos[0].reward_last_update_time,
                            )),
                            reward_rates: result
                                .reward_infos
                                .iter()
                                .map(|info| Decimal::from(info.reward_per_second))
                                .collect(),
                            reward_tokens_per_token_stored: result
                                .reward_infos
                                .iter()
                                .map(|info| Decimal::from(info.acc_reward_per_share))
                                .collect(),
                        });
                        println!("V6 global_farm_dooot: {:#?}", global_farm_dooot);
                        dooot.push(global_farm_dooot);
                    }
                }
            }
        }
        Ok(())
    }
}

// impl StateSource for RaydiumStaking {
//     fn get_state(
//         &self,
//         _config: Option<String>,
//         acct_provider: impl crate::state_source::AccountProvider,
//         tx: std::sync::mpsc::SyncSender<Dooot>,
//     ) -> Result<()> {
//         let block_time =
//             convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
//         let raydium_pk = RAYDIUM_STAKING_PROGRAM_ID.parse::<Pubkey>()?;
//         let raydium_accts_iter = acct_provider.program_accounts(raydium_pk, None);
//
//         for acct in raydium_accts_iter {
//             let pk = acct.pubkey;
//             let data = acct.account.data();
//
//             let farm_layout = RaydiumStaking::parse_raydium_farm_layout(data)?;
//             match farm_layout {
//                 RaydiumFarmLayout::V3(ref result) => {
//                     let user_farm_dooot = Dooot::FarmUState(UFarmStateDooot{
//                         time: block_time,
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.clone(),
//                         token_deposits: vec![Decimal::from(result.total_reward)],
//                         // pending_rewards_a = (user_staked_lp_tokens * reward_per_share_net_a) - claimed_rewards_a
//                         // pending_rewards_b = (user_staked_lp_tokens * reward_per_share_net_b) - claimed_rewards_b
//                         reward_tokens_pending: vec![Decimal::from(result.reward_per_share_net)],
//                         reward_tokens_complete: vec![Decimal::from(result.re)], //todo: complete this
//                     });
//                     tx.send(user_farm_dooot)?;
//
//                     let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
//                         time: block_time,
//                         farm_pubkey: pk.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         reward_rates: vec![Decimal::from(result.reward_per_block)],
//                         reward_tokens_per_token_stored: vec![Decimal::from(
//                             result.reward_per_share_net,
//                         )],
//                     });
//
//                     tx.send(global_farm_dooot)?;
//                 }
//                 RaydiumFarmLayout::V5(ref result) => {
//                     let user_farm_dooot = Dooot::FarmUState(UFarmStateDooot{
//                         time: block_time,
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.clone(),
//                         token_deposits: vec![Decimal::from(result.total_reward), Decimal::from(result.total_reward_b)],
//                         reward_tokens_pending: vec![Decimal::from(result.per_share), Decimal::from(result.per_share_b)],
//                         reward_tokens_complete: vec![Decimal::from(result.per_share), Decimal::from(result.per_share_b)],
//                     });
//                     tx.send(user_farm_dooot)?;
//
//                     let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
//                         time: block_time,
//                         farm_pubkey: pk.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         reward_rates: vec![
//                             Decimal::from(result.per_block),
//                             Decimal::from(result.per_block_b),
//                         ],
//                         reward_tokens_per_token_stored: vec![
//                             Decimal::from(result.per_share),
//                             Decimal::from(result.per_share_b),
//                         ],
//                     });
//
//                     tx.send(global_farm_dooot)?;
//                 }
//                 RaydiumFarmLayout::V6(ref result) => {
//                     let deposit_token_vault = result.lp_mint.clone();
//                     let reward_token_vaults = result
//                         .reward_infos
//                         .iter()
//                         .filter(|info| info.reward_state != 0) // Only include active rewards
//                         .map(|info| {
//                             Ok(FarmInfoUnderlyingMintVault {
//                                 mint: info.reward_mint.clone(),
//                                 vault: info.reward_vault.clone(),
//                             })
//                         })
//                         .collect::<Result<Vec<_>>>()?;
//
//                     let farm_dooot = Dooot::FarmInfo(FarmInfoDooot {
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: result.lp_mint.clone(),
//                             vault: result.lp_vault.clone(),
//                         }],
//                         reward_token_vaults,
//                         farm_pubkey: pk.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.into(),
//                     });
//
//                     tx.send(farm_dooot)?;
//
//                     let reward_rates = result
//                         .reward_infos
//                         .iter()
//                         .filter(|info| info.reward_state != 0)
//                         .map(|info| Decimal::from(info.reward_per_second))
//                         .collect();
//
//                     let reward_tokens_per_token_stored = result
//                         .reward_infos
//                         .iter()
//                         .filter(|info| info.reward_state != 0)
//                         .map(|info| Decimal::from(info.acc_reward_per_share))
//                         .collect();
//
//                     let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
//                         time: block_time,
//                         farm_pubkey: pk.to_string(),
//                         last_updated_slot: Some(Decimal::from(
//                             result.reward_infos[0].reward_last_update_time,
//                         )),
//                         reward_rates,
//                         reward_tokens_per_token_stored,
//                     });
//
//                     tx.send(global_farm_dooot)?;
//                 }
//             }
//         }
//
//         Ok(())
//     }
//
//     fn get_name(&self) -> &'static str {
//         "RaydiumStaking"
//     }
// }

#[derive(Debug)]
pub struct RaydiumFarmLayoutV3 {
    pub state: u64,
    pub nonce: u64,
    pub pool_lp_token_account: String,
    pub pool_reward_token_account: String,
    pub owner: String,
    pub fee_owner: String,
    pub fee_y: u64,
    pub fee_x: u64,
    pub total_reward: u64,
    pub reward_per_share_net: u64,
    pub last_block: u64,
    pub reward_per_block: u64,
    pub padding: [u8; 8],
}

#[derive(Debug)]
pub struct RaydiumFarmLayoutV5 {
    pub state: u64,                          // 8 bytes
    pub nonce: u64,                          // 8 bytes
    pub pool_lp_token_account: String,       // 32 bytes
    pub pool_reward_token_account: String,   // 32 bytes
    pub total_reward: u64,                   // 8 bytes
    pub per_share: u128,                     // 16 bytes
    pub per_block: u64,                      // 8 bytes
    pub option: u8,                          // 1 byte
    pub padding1: [u8; 7],                   // 7 bytes (to align)
    pub pool_reward_token_account_b: String, // 32 bytes
    pub total_reward_b: u64,                 // 8 bytes
    pub per_share_b: u128,                   // 16 bytes
    pub per_block_b: u64,                    // 8 bytes
    pub last_block: u64,                     // 8 bytes
    pub owner: String,                       // 32 bytes
}

#[derive(Debug, Default)]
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
    pub reward_vault: String,         //32 bytes
    pub reward_mint: String,          //32 bytes
    pub reward_sender: String,        //32 bytes
    pub reward_type: u64,             // 8 bytes
    pub padding: [u64; 15],           //120 bytes (15 * 8 bytes)
}

#[derive(Debug)]
pub struct RaydiumFarmLayoutV6 {
    pub version: u64,                                     // 8 bytes
    pub state: u64,                                       // 8 bytes
    pub nonce: u64,                                       // 8 bytes
    pub valid_reward_token_num: u64,                      // 8 bytes
    pub reward_multiplier: u128,                          //16 bytes
    pub reward_period_max: u64,                           // 8 bytes
    pub reward_period_min: u64,                           // 8 bytes
    pub reward_period_extend: u64,                        // 8 bytes
    pub lp_mint: String,                                  //32 bytes
    pub lp_vault: String,                                 //32 bytes
    pub reward_infos: [RaydiumFarmLayoutV6RewardInfo; 5], //5 * 304 bytes
    pub creator: String,                                  //32 bytes
    pub unknown_key: String,                              //32 bytes
    pub padding: [u64; 32],                               //256 bytes (32 * 8 bytes)
}

#[derive(Debug)]
pub enum RaydiumFarmLayout {
    V3(RaydiumFarmLayoutV3),
    V5(RaydiumFarmLayoutV5),
    V6(Box<RaydiumFarmLayoutV6>),
}

impl RaydiumStaking {
    pub fn parse_u64_array<const N: usize>(data: &[u8]) -> Result<[u64; N]> {
        if data.len() != N * 8 {
            return Err(anyhow!("Invalid data length for u64 array"));
        }
        let mut arr = [0u64; N];
        for i in 0..N {
            arr[i] = u64::from_le_bytes(data[i * 8..(i + 1) * 8].try_into()?);
        }
        Ok(arr)
    }

    pub fn parse_raydium_farm_layout(data: &[u8]) -> Result<RaydiumFarmLayout> {
        match data.len() {
            200 => {
                let layout_v3 = Self::parse_raydium_farm_layout_v3(data)?;
                Ok(RaydiumFarmLayout::V3(layout_v3))
            }
            224 => {
                let layout_v5 = Self::parse_raydium_farm_layout_v5(data)?;
                Ok(RaydiumFarmLayout::V5(layout_v5))
            }
            len if len >= 1984 => {
                let layout_v6 = Self::parse_raydium_farm_layout_v6(data)?;
                Ok(RaydiumFarmLayout::V6(Box::new(layout_v6)))
            }
            _ => Err(anyhow::anyhow!(
                "Unknown Raydium farm layout, data length: {}",
                data.len()
            )),
        }
    }
    pub fn parse_raydium_farm_layout_v3(data: &[u8]) -> Result<RaydiumFarmLayoutV3> {
        if data.len() != 200 {
            return Err(anyhow::anyhow!("Data length is not 200 bytes"));
        }
        let mut offset = 0;

        let state = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let nonce = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let pool_lp_token_account = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let pool_reward_token_account = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let owner = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let fee_owner = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let fee_y = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let fee_x = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let total_reward = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let reward_per_share_net = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let last_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let reward_per_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let padding = data[offset..offset + 8].try_into()?;
        offset += 8;

        if offset != 200 {
            return Err(anyhow::anyhow!(
                "Did not parse all data, offset at {}",
                offset
            ));
        }

        Ok(RaydiumFarmLayoutV3 {
            state,
            nonce,
            pool_lp_token_account,
            pool_reward_token_account,
            owner,
            fee_owner,
            fee_y,
            fee_x,
            total_reward,
            reward_per_share_net,
            last_block,
            reward_per_block,
            padding,
        })
    }
    pub fn parse_raydium_farm_layout_v5(data: &[u8]) -> Result<RaydiumFarmLayoutV5> {
        if data.len() != 224 {
            return Err(anyhow::anyhow!("Data length is not 224 bytes for V5"));
        }
        let mut offset = 0;

        let state = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let nonce = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let pool_lp_token_account = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let pool_reward_token_account = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let total_reward = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let per_share = u128::from_le_bytes(data[offset..offset + 16].try_into()?);
        offset += 16;

        let per_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let option = data[offset];
        offset += 1;

        let padding1 = data[offset..offset + 7].try_into()?;
        offset += 7;

        let pool_reward_token_account_b = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let total_reward_b = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let per_share_b = u128::from_le_bytes(data[offset..offset + 16].try_into()?);
        offset += 16;

        let per_block_b = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let last_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let owner = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        if offset != 224 {
            return Err(anyhow::anyhow!(
                "Did not parse all data, offset at {}",
                offset
            ));
        }

        Ok(RaydiumFarmLayoutV5 {
            state,
            nonce,
            pool_lp_token_account,
            pool_reward_token_account,
            total_reward,
            per_share,
            per_block,
            option,
            padding1,
            pool_reward_token_account_b,
            total_reward_b,
            per_share_b,
            per_block_b,
            last_block,
            owner,
        })
    }
    pub fn parse_raydium_farm_layout_v6(data: &[u8]) -> Result<RaydiumFarmLayoutV6> {
        if data.len() < 1984 {
            return Err(anyhow!("Data length is insufficient for V6"));
        }
        let mut offset = 0;

        let version = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        if version != 6 {
            return Err(anyhow!("Unexpected version number: {}", version));
        }

        let state = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let nonce = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let valid_reward_token_num = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let reward_multiplier = u128::from_le_bytes(data[offset..offset + 16].try_into()?);
        offset += 16;

        let reward_period_max = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let reward_period_min = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let reward_period_extend = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let lp_mint = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let lp_vault = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let reward_info_data = &data[offset..offset + (304 * 5)];
        offset += 304 * 5;

        let reward_infos =
            array_init::try_array_init(|i| -> Result<RaydiumFarmLayoutV6RewardInfo> {
                let start = i * 304;
                let end = start + 304;
                let reward_info_data = &reward_info_data[start..end];
                let reward_info = RaydiumFarmLayoutV6RewardInfo {
                    reward_state: u64::from_le_bytes(reward_info_data[0..8].try_into()?),
                    reward_open_time: u64::from_le_bytes(reward_info_data[8..16].try_into()?),
                    reward_end_time: u64::from_le_bytes(reward_info_data[16..24].try_into()?),
                    reward_last_update_time: u64::from_le_bytes(
                        reward_info_data[24..32].try_into()?,
                    ),
                    total_reward: u64::from_le_bytes(reward_info_data[32..40].try_into()?),
                    total_reward_emissioned: u64::from_le_bytes(
                        reward_info_data[40..48].try_into()?,
                    ),
                    reward_claimed: u64::from_le_bytes(reward_info_data[48..56].try_into()?),
                    reward_per_second: u64::from_le_bytes(reward_info_data[56..64].try_into()?),
                    acc_reward_per_share: u128::from_le_bytes(reward_info_data[64..80].try_into()?),
                    reward_vault: Pubkey::from_bytes(&reward_info_data[80..112])
                        .map(|pk| pk.to_string())
                        .map_err(|e| anyhow!(e))?,
                    reward_mint: Pubkey::from_bytes(&reward_info_data[112..144])
                        .map(|pk| pk.to_string())
                        .map_err(|e| anyhow!(e))?,
                    reward_sender: Pubkey::from_bytes(&reward_info_data[144..176])
                        .map(|pk| pk.to_string())
                        .map_err(|e| anyhow!(e))?,
                    reward_type: u64::from_le_bytes(reward_info_data[176..184].try_into()?),
                    padding: Self::parse_u64_array::<15>(&reward_info_data[184..304])?,
                };
                Ok(reward_info)
            })?;

        let creator = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let unknown_key = Pubkey::from_bytes(&data[offset..offset + 32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        offset += 32;

        let padding = Self::parse_u64_array::<32>(&data[offset..offset + 256])?;

        Ok(RaydiumFarmLayoutV6 {
            version,
            state,
            nonce,
            valid_reward_token_num,
            reward_multiplier,
            reward_period_max,
            reward_period_min,
            reward_period_extend,
            lp_mint,
            lp_vault,
            reward_infos,
            creator,
            unknown_key,
            padding,
        })
    }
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
        // let path = "./tests/ray_staking/txn_raydium_staking_uAd7Hhfm1Bbjvk8iSzcNLSXVHpGyHsKqFb2FdRSkKUUoNbH7EiWpnEas96zX2xytwThsvnN4Gk4Km95mkk4hTnQ.json";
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
        // assert_eq!(dooot.len(), 0);
    }
}
