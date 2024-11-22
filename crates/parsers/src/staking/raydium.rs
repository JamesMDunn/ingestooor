use std::sync::Arc;

use solana_sdk::pubkey::Pubkey;
use std::convert::TryInto;

use anyhow::{Context, Result};
use async_trait::async_trait;

use step_ingestooor_sdk::{
    dooot::{Dooot, FarmInfoDooot, FarmInfoUnderlyingMintVault, GFarmStateDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const RAYDIUM_STAKING_PROGRAM_ID: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";
pub struct RaydiumStaking;

//TODO: https://github.com/step-finance/step-common/blob/master/packages/farms/src/lib/info/raydium/layout.ts -> there is different layout types, check this out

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
        let _blocktime = time.and_utc().timestamp() as u64;
        let accts = txn
            .iter_accounts()
            .filter(|p| p.owner_program == Some(RAYDIUM_STAKING_PROGRAM_ID));
        for acct in accts {
            let Some(data) = acct.unpack_post_datum()? else {
                continue;
            };

            if !acct.datum_changed {
                continue;
            }

            let was_created = acct.pre_datum.is_none();

            let farm_layout = RaydiumStaking::parse_raydium_farm_layout(&data)?;
            println!("Parsed farm layout: {:#?}", farm_layout);

            match farm_layout {
                RaydiumFarmLayout::V3(result) => {
                    // Handle V3-specific logic
                    println!("V3 result: {:#?}", result);
                }
                RaydiumFarmLayout::V5(result) => {
                    // Handle V5-specific logic
                    println!("V5 result: {:#?}", result);
                }
                RaydiumFarmLayout::V6(result) => {
                    // Handle V6-specific logic
                    println!("V6 result: {:#?}", result);
                }
            }

            if was_created {
                let farm_dooot = Dooot::FarmInfo(FarmInfoDooot {
                    deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                        mint: todo!(),
                        vault: todo!(),
                    }],
                    reward_token_vaults: vec![
                        FarmInfoUnderlyingMintVault {
                            mint: todo!(),
                            vault: todo!(),
                        },
                        FarmInfoUnderlyingMintVault {
                            mint: todo!(),
                            vault: todo!(),
                        },
                    ],
                    farm_pubkey: todo!(),
                    program_pubkey: todo!(),
                });
                dooot.push(farm_dooot);
            }

            let global_farm_dooot = Dooot::FarmGState(GFarmStateDooot {
                time: todo!(),
                farm_pubkey: todo!(),
                last_updated_slot: todo!(),
                reward_rates: todo!(),
                reward_tokens_per_token_stored: vec![todo!()],
            });
            dooot.push(global_farm_dooot);
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct RaydiumFarmLayoutV3 {
    pub state: u64,
    pub nonce: u64,
    pub pool_lp_token_account: Pubkey,
    pub pool_reward_token_account: Pubkey,
    pub owner: Pubkey,
    pub fee_owner: Pubkey,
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

#[derive(Debug, Copy)]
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

#[derive(Debug)]
pub enum RaydiumFarmLayout {
    V3(RaydiumFarmLayoutV3),
    V5(RaydiumFarmLayoutV5),
    V6(RaydiumFarmLayoutV6),
}

impl RaydiumStaking {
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
                Ok(RaydiumFarmLayout::V6(layout_v6))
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

            let state = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let nonce = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let pool_lp_token_account = *Pubkey::from_bytes(&data[offset..offset+32]).unwrap();
            offset += 32;

            let pool_reward_token_account = *Pubkey::from_bytes(&data[offset..offset+32]).unwrap();
            offset += 32;

            let owner = *Pubkey::from_bytes(&data[offset..offset+32]).unwrap();
            offset += 32;

            let fee_owner = *Pubkey::from_bytes(&data[offset..offset+32]).unwrap();
            offset += 32;

            let fee_y = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let fee_x = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let total_reward = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let reward_per_share_net = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let last_block = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let reward_per_block = u64::from_le_bytes(data[offset..offset+8].try_into()?);
            offset += 8;

            let padding = data[offset..offset+8].try_into().unwrap();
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
                padding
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

        let pool_lp_token_account = *Pubkey::from_bytes(&data[offset..offset + 32]).unwrap();
        offset += 32;

        let pool_reward_token_account = *Pubkey::from_bytes(&data[offset..offset + 32]).unwrap();
        offset += 32;

        let total_reward = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let per_share = u128::from_le_bytes(data[offset..offset + 16].try_into()?);
        offset += 16;

        let per_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let option = data[offset];
        offset += 1;

        let padding1 = data[offset..offset + 7].try_into().unwrap();
        offset += 7;

        let pool_reward_token_account_b = *Pubkey::from_bytes(&data[offset..offset + 32]).unwrap();
        offset += 32;

        let total_reward_b = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let per_share_b = u128::from_le_bytes(data[offset..offset + 16].try_into()?);
        offset += 16;

        let per_block_b = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let last_block = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let owner = *Pubkey::from_bytes(&data[offset..offset + 32]).unwrap();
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
            return Err(anyhow::anyhow!("Data length is insufficient for V6"));
        }
        let mut offset = 0;

        let version = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        // Ensure version matches expected value (e.g., 6)
        if version != 6 {
            return Err(anyhow::anyhow!("Unexpected version number: {}", version));
        }

        // Parse other fields accordingly
        let state = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        let nonce = u64::from_le_bytes(data[offset..offset + 8].try_into()?);
        offset += 8;

        // Continue parsing all fields as per the struct definition
        // This includes parsing the array of `reward_infos`

        // For brevity, we're omitting the detailed parsing code here
        // Ensure that you correctly parse each field and handle offsets

        // Finally, return the parsed struct
        Ok(RaydiumFarmLayoutV6 {
            version,
            state,
            nonce,
            //todo: these are not deserialized
            valid_reward_token_num: 0, // Replace with actual parsed value
            reward_multiplier: 0,
            reward_period_max: 0,
            reward_period_min: 0,
            reward_period_extend: 0,
            lp_mint: Pubkey::default(),
            lp_vault: Pubkey::default(),
            reward_infos: [RaydiumFarmLayoutV6RewardInfo::default(); 5],
            creator: Pubkey::default(),
            unknown_key: Pubkey::default(),
            padding: [0u64; 32],
        })
    }
}

impl Default for RaydiumFarmLayoutV6RewardInfo {
    fn default() -> Self {
        RaydiumFarmLayoutV6RewardInfo {
            reward_state: 0,
            reward_open_time: 0,
            reward_end_time: 0,
            reward_last_update_time: 0,
            total_reward: 0,
            total_reward_emissioned: 0,
            reward_claimed: 0,
            reward_per_second: 0,
            acc_reward_per_share: 0,
            reward_vault: Pubkey::default(),
            reward_mint: Pubkey::default(),
            reward_sender: Pubkey::default(),
            reward_type: 0,
            padding: [0u64; 15],
        }
    }
}

// impl RaydiumStaking {
//     pub fn parse_raydium_farm_layout_v3(data: &[u8]) -> Result<RaydiumFarmLayoutV3> {
//         if data.len() != 200 {
//             return Err(anyhow::anyhow!("Data length is not 200 bytes"));
//         }
//         let mut offset = 0;
//
//         let state = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let nonce = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let pool_lp_token_account = *Pubkey::from_bytes(&data[offset..offset+32]).expect("should decode");
//         offset += 32;
//
//         let pool_reward_token_account = *Pubkey::from_bytes(&data[offset..offset+32]).expect("should decode");
//         offset += 32;
//
//         let owner = *Pubkey::from_bytes(&data[offset..offset+32]).expect("should decode");
//         offset += 32;
//
//         let fee_owner = *Pubkey::from_bytes(&data[offset..offset+32]).expect("should decode");
//         offset += 32;
//
//         let fee_y = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let fee_x = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let total_reward = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let reward_per_share_net = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let last_block = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let reward_per_block = u64::from_le_bytes(data[offset..offset+8].try_into()?);
//         offset += 8;
//
//         let padding = data[offset..offset+8].try_into().unwrap();
//         offset += 8;
//
//         if offset != 200 {
//             return Err(anyhow::anyhow!(
//             "Did not parse all data, offset at {}",
//             offset
//         ));
//         }
//
//         Ok(RaydiumFarmLayoutV3 {
//             state,
//             nonce,
//             pool_lp_token_account,
//             pool_reward_token_account,
//             owner,
//             fee_owner,
//             fee_y,
//             fee_x,
//             total_reward,
//             reward_per_share_net,
//             last_block,
//             reward_per_block,
//             padding
//         })
//     }}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amm::saber::SaberPools;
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
        let path = "./tests/ray_staking/txn_raydium_staking_uAd7Hhfm1Bbjvk8iSzcNLSXVHpGyHsKqFb2FdRSkKUUoNbH7EiWpnEas96zX2xytwThsvnN4Gk4Km95mkk4hTnQ.json";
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
        // println!("{:?}", dooot);
        // assert_eq!(dooot.len(), 0);
    }
}
use log;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use step_ingestooor_sdk::trait_defs::pod_types::RefFromByteRef;

fn write_txn_to_local_file(decoded_transaction: &impl TransactionLike, str: String) {
    let signature = decoded_transaction.get_signature();
    let file_name = if signature.is_empty() {
        let start = SystemTime::now();
        let since_the_epoch = start
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards");
        format!("txn_{}_{}.json", str, since_the_epoch.as_secs())
    } else {
        format!("txn_{}_{}.json", str, signature)
    };

    log::info!("writing txn to file: {}", file_name);

    let serialized_txn =
        serde_json::to_string(decoded_transaction).expect("Unable to serialize txn");
    fs::write(file_name, serialized_txn).expect("Unable to write file");
}
