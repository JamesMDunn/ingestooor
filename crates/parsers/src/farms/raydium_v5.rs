use std::collections::{HashMap, HashSet};

use solana_sdk::pubkey::Pubkey;
use step_ingestooor_sdk::trait_defs::transaction::{TxAccountInfoStage};

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Result;
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use solana_sdk::account::ReadableAccount;
use step_ingestooor_sdk::dooot::FarmUserDooot;
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
use step_ingestooor_sdk::{
    dooot::{Dooot, FarmGlobalDooot, FarmInfoDooot, FarmInfoUnderlyingMintVault},
    trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

pub const RAYDIUM_FARM_PROGRAM_ID_V5: &str = "9KEPoZmtHUrBbhWN1v1KWLMkkvwY6WLtAVUCPRtRjP4z";

pub struct RaydiumFarmsV5;

#[async_trait]
impl TransactionParserTrait for RaydiumFarmsV5 {
    fn get_name(&self) -> &'static str {
        "RaydiumFarmsV5"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            RAYDIUM_FARM_PROGRAM_ID_V5.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();
        let current_slot = txn.get_slot();

        let accts = txn.iter_accounts();

        for acct in accts {
            if let Some(data) = acct.unpack_post_datum()? {
                if !acct.datum_changed {
                    continue;
                }

                match data.len() {
                    224 => {
                        let farm = RaydiumFarmStateV5::try_from_slice(&data)?;

                        let lp_vault_pk = farm.pool_lp_token_account;
                        let reward_vault_pk = farm.pool_reward_token_account;
                        let reward_vault_pk_b = farm.pool_reward_token_account_b;

                        if acct.was_created {
                            let lp_vault_info = txn.get_token_account_data_by_key(&lp_vault_pk.to_string())?;
                            let reward_vault_info = txn.get_token_account_data_by_key(&reward_vault_pk.to_string())?;
                            let reward_vault_info_b = txn.get_token_account_data_by_key(&reward_vault_pk_b.to_string())?;

                            // reward b may or may not be defined

                            let farm_info = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_FARM_PROGRAM_ID_V5.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: lp_vault_info.mint,
                                    vault: lp_vault_pk.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: reward_vault_info.mint,
                                    vault: reward_vault_pk.to_string(),
                                }, FarmInfoUnderlyingMintVault {
                                    mint: reward_vault_info_b.mint,
                                    vault: reward_vault_pk_b.to_string(),
                                }],
                            };
                            dooots.push(Dooot::FarmInfo(farm_info));
                        }

                        let total_qty_staked = txn
                            .get_token_account_balance(&lp_vault_pk.to_string(), TxAccountInfoStage::Post)?
                            .unwrap_or(0);

                        let global_farm_dooot = FarmGlobalDooot {
                            time,
                            per_unit_type: 0,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated: farm.last_slot,
                            reward_end: None, 
                            reward_rates: vec![farm.per_slot_reward, farm.per_slot_reward_b],
                            reward_atoms_per_atom_stored: vec![farm.per_share_reward.to_string()],
                            total_qty_staked,
                            closed: false,
                        };
                        dooots.push(Dooot::FarmGlobal(global_farm_dooot));
                    }
                    96 => {
                        let farm = RaydiumFarmLedgerV5_1::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: farm.deposited,
                            reward_atoms_pending: vec![], // no reward atoms pending for ray v5
                            reward_atoms_per_atom_complete: vec![farm.reward_debts[0].to_string()],
                            closed: false,
                        };
                        dooots.push(Dooot::FarmUser(user_farm_dooot));
                    }
                    248 => {
                        let farm = RaydiumFarmLedgerV5_2::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: farm.deposited,
                            reward_atoms_pending: vec![], // no reward atoms pending for ray v5
                            reward_atoms_per_atom_complete: vec![farm.reward_debts[0].to_string()],
                            closed: false,
                        };
                        dooots.push(Dooot::FarmUser(user_farm_dooot));
                    }
                    _ => {
                        continue;
                    }
                }
            } else if acct.was_closed {
                let data = acct
                .unpack_pre_datum()?
                .ok_or(anyhow::anyhow!("Failed to get pre data"))?;

                match data.len() {
                    224 => {
                        // zero out the farm global dooot for a closed farm
                        let global_farm_dooot = FarmGlobalDooot {
                            time,
                            per_unit_type: 0,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated: current_slot,
                            reward_end: None,
                            reward_rates: vec![0],
                            reward_atoms_per_atom_stored: vec!["0".to_string()],
                            total_qty_staked: 0,
                            closed: true,
                        };
                        dooots.push(Dooot::FarmGlobal(global_farm_dooot));
                    }
                    96 => {
                        let farm = RaydiumFarmLedgerV5_1::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: 0,
                            reward_atoms_pending: vec![],
                            reward_atoms_per_atom_complete: vec!["0".to_string()],  
                            closed: true,
                        };
                        dooots.push(Dooot::FarmUser(user_farm_dooot));
                    }
                    248 => {
                        let farm = RaydiumFarmLedgerV5_2::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: 0,
                            reward_atoms_pending: vec![], 
                            reward_atoms_per_atom_complete: vec!["0".to_string()],
                            closed: true,
                        };
                        dooots.push(Dooot::FarmUser(user_farm_dooot));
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

impl StateSource for RaydiumFarmsV5 {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let raydium_pk = RAYDIUM_FARM_PROGRAM_ID_V5.parse::<Pubkey>()?;
        let raydium_accts_iter = acct_provider.program_accounts(raydium_pk, None);

        let mut raydium_farm_lookup: HashMap<Pubkey, RaydiumFarmStateV5> = HashMap::new();
        let mut vault_info_lookup: HashMap<Pubkey, (String, u64)> = HashMap::new();
        let mut vault_accounts = HashSet::new();


        for acct in raydium_accts_iter {
            let pk = acct.pubkey;
            let data = acct.account.data();
            match data.len() {
                224 => {
                    let farm = RaydiumFarmStateV5::try_from_slice(&data)?;
                    raydium_farm_lookup.insert(pk, farm.clone());
                    vault_accounts.insert(farm.pool_lp_token_account);
                    vault_accounts.insert(farm.pool_reward_token_account);
                    vault_accounts.insert(farm.pool_reward_token_account_b);
                }
                96 => {
                    let farm = RaydiumFarmLedgerV5_1::try_from_slice(&data)?;

                    let deposit_balance = farm.deposited;
                    let reward_a_complete = farm.reward_debts[0];
                    let reward_a_per_atom_complete = if deposit_balance == 0 {
                        0
                    } else {
                        reward_a_complete / deposit_balance
                    };

                    let user_info_dooot = Dooot::FarmUser(FarmUserDooot {
                        time,
                        farm_pubkey: farm.id.to_string(),
                        user_pubkey: farm.owner.to_string(),
                        qty_staked: deposit_balance,
                        reward_atoms_pending: vec![], // no reward atoms pending for ray v3
                        reward_atoms_per_atom_complete: vec![reward_a_per_atom_complete.to_string()],
                        closed: false,
                    });
                    tx.send(user_info_dooot)?;
                }
                248 => {
                    let farm = RaydiumFarmLedgerV5_2::try_from_slice(&data)?;

                    let deposit_balance = farm.deposited;
                    let reward_a_complete = farm.reward_debts[0]; // handle u128 idk wtf
                    let reward_a_per_atom_complete = if deposit_balance == 0 {
                        0
                    } else {
                        reward_a_complete / deposit_balance as u128
                    };

                    let user_info_dooot = Dooot::FarmUser(FarmUserDooot {
                        time,
                        farm_pubkey: farm.id.to_string(),
                        user_pubkey: farm.owner.to_string(),
                        qty_staked: deposit_balance,
                        reward_atoms_pending: vec![], // no reward atoms pending for ray v3
                        reward_atoms_per_atom_complete: vec![reward_a_per_atom_complete.to_string()],
                        closed: false,
                    });
                    tx.send(user_info_dooot)?;
                }
                _ => {
                    continue;
                }
            }   
          
        }

        let all_accounts_iter = acct_provider.all_accounts();
        for acct in all_accounts_iter {
            let pk = acct.pubkey;
            if vault_accounts.contains(&pk) {
                let data = acct.account.data();
                let mint = Pubkey::try_from(&data[0..32])?.to_string();
                let amount = u64::from_le_bytes(data[64..72].try_into()?);
                vault_info_lookup.insert(pk, (mint, amount));
            }
        }

        for (farm_pk, farm_info) in raydium_farm_lookup {
            let farm_info_dooot = Dooot::FarmInfo(FarmInfoDooot {
                farm_pubkey: farm_pk.to_string(),
                program_pubkey: RAYDIUM_FARM_PROGRAM_ID_V5.to_string(),
                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                    mint: vault_info_lookup.get(&farm_info.pool_lp_token_account).unwrap().0.clone(),
                    vault: farm_info.pool_lp_token_account.to_string(),
                }],
                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                    mint: vault_info_lookup.get(&farm_info.pool_reward_token_account).unwrap().0.clone(),
                    vault: farm_info.pool_reward_token_account.to_string(),
                }, FarmInfoUnderlyingMintVault {
                    mint: vault_info_lookup.get(&farm_info.pool_reward_token_account_b).unwrap().0.clone(),
                    vault: farm_info.pool_reward_token_account_b.to_string(),
                }],
            });
            tx.send(farm_info_dooot)?;

            let total_qty_staked = vault_info_lookup.get(&farm_info.pool_lp_token_account).unwrap().1;
            
            let global_farm_dooot = Dooot::FarmGlobal(FarmGlobalDooot {
                time,
                per_unit_type: 0, // per slot
                farm_pubkey: farm_pk.to_string(),
                last_updated: farm_info.last_slot,
                reward_end: None,
                reward_rates: vec![farm_info.per_slot_reward],
                reward_atoms_per_atom_stored: vec![farm_info.per_share_reward.to_string()],
                total_qty_staked,
                closed: false,
            });
            tx.send(global_farm_dooot)?;
        }
        
        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "RaydiumFarmsV5"
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::test_utils::init_test_extras_bare,
    };

    use super::*;

    #[tokio::test]
    async fn test_deposit_v5() {
        let file = fs::read_to_string("./tests/raydium/farms/deposit_v5.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = RaydiumFarmsV5 {};
        let (step_utils, cache) = init_test_extras_bare().await;

        let mut dooots = vec![];
        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        if let (Dooot::FarmGlobal(global), Dooot::FarmUser(user)) = (&dooots[0], &dooots[1]) {
            let current_slot = 352035370 as u64;
            let total_reward = calculate_pending_rewards(global, user, current_slot);

            // assert_eq!(total_reward, 0);
        }
    }

    fn calculate_pending_rewards(
        global: &FarmGlobalDooot,
        user: &FarmUserDooot,
        current_slot: u64,
    ) -> u128 {
        let last_slot = global.last_updated;
        let reward_rate = global.reward_rates[0];
        let total_qty_staked = global.total_qty_staked;
        let reward_atoms_per_atom_stored = global.reward_atoms_per_atom_stored[0].parse::<u128>().unwrap();
    
        let reward_atoms_per_atom_elapsed = ((current_slot - last_slot) * reward_rate) as u128 * 1_000_000_000 / total_qty_staked as u128;
        let total_reward_per_atom = reward_atoms_per_atom_stored + reward_atoms_per_atom_elapsed;
    
        let reward_atoms_per_atom_complete = user.reward_atoms_per_atom_complete[0].parse::<u128>().unwrap();
        let qty_staked = user.qty_staked as u128;
    
        let reward_owed = qty_staked * total_reward_per_atom / 1_000_000_000;
    
        // NOTE: For Raydium V5, 'reward_atoms_per_atom_complete' is a *total* not a "per atom" value.
        let total_reward = reward_owed - reward_atoms_per_atom_complete;
    
        total_reward
    }
}

/// -> https://github.com/step-finance/step-common/blob/master/packages/farms/src/lib/info/raydium/layout.ts
#[derive(Debug, BorshDeserialize, BorshSerialize, Clone)]
pub struct RaydiumFarmStateV5 {
    pub state: u64,
    pub nonce: u64,
    pub pool_lp_token_account: Pubkey,
    pub pool_reward_token_account: Pubkey,
    pub total_reward: u64,
    pub per_share_reward: u128,
    pub per_slot_reward: u64,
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