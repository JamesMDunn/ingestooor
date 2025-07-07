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

pub const RAYDIUM_FARM_PROGRAM_ID_V3: &str = "EhhTKczWMGQt46ynNeRX1WfeagwwJd7ufHvCDjRxjo5Q";

pub struct RaydiumFarmsV3;

#[async_trait]
impl TransactionParserTrait for RaydiumFarmsV3 {
    fn get_name(&self) -> &'static str {
        "RaydiumFarmsV3"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(RAYDIUM_FARM_PROGRAM_ID_V3.into()),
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

        let accts = txn.iter_accounts();

        for acct in accts {
            if let Some(data) = acct.unpack_post_datum()? {
                if !acct.datum_changed {
                    continue;
                }

                match data.len() {
                    200 => {
                        let farm = RaydiumFarmStateV3::try_from_slice(&data)?;

                        if acct.was_created {
                            let lp_vault_info = txn.get_token_account_data_by_key(&farm.lp_vault.to_string())?;
                            let reward_vault_info = txn.get_token_account_data_by_key(&farm.reward_vault.to_string())?;

                            let farm_info = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_FARM_PROGRAM_ID_V3.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: lp_vault_info.mint,
                                    vault: farm.lp_vault.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: reward_vault_info.mint,
                                    vault: farm.reward_vault.to_string(),
                                }],
                            };
                            dooot.push(Dooot::FarmInfo(farm_info));
                        }

                        let total_qty_staked = txn
                            .get_token_account_balance(&farm.lp_vault.to_string(), TxAccountInfoStage::Post)?
                            .unwrap_or(0);


                        let global_farm_dooot = FarmGlobalDooot {
                            time,
                            per_unit_type: 0,
                            farm_pubkey: acct.pubkey.to_string(),
                            last_updated: farm.last_slot,
                            reward_end: None,  // NO REWARD END FOR RAY V3V5, THE RATE JUST BECOMES 0??
                            reward_rates: vec![farm.per_slot_reward],
                            reward_atoms_per_atom_stored: vec![farm.per_share_reward.to_string()],
                            total_qty_staked,
                        };
                        dooot.push(Dooot::FarmGlobal(global_farm_dooot));
                    }
                    88 => {
                        let farm = RaydiumFarmLedgerV3_1::try_from_slice(&data)?;

                        let deposit_balance = farm.deposited;
                        let reward_atoms_complete = farm.reward_debts[0]; // only a single reward for ray v3
                        let reward_atoms_per_atom_complete = if deposit_balance == 0 {
                            0
                        } else {
                            reward_atoms_complete / deposit_balance
                        };

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: deposit_balance,
                            reward_atoms_pending: vec![], // no reward atoms pending for ray v3
                            reward_atoms_per_atom_complete: vec![reward_atoms_per_atom_complete.to_string()],
                            closed: false,
                        };
                        dooot.push(Dooot::FarmUser(user_farm_dooot));
                    }
                    232 => {
                        let farm = RaydiumFarmLedgerV3_2::try_from_slice(&data)?;

                        let deposit_balance = farm.deposited;
                        let reward_atoms_complete = farm.reward_debts[0]; // only a single reward for ray v3
                        let reward_atoms_per_atom_complete = if deposit_balance == 0 {
                            0
                        } else {
                            reward_atoms_complete / deposit_balance as u128
                        };

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: deposit_balance,
                            reward_atoms_pending: vec![], // no reward atoms pending for ray v3
                            reward_atoms_per_atom_complete: vec![reward_atoms_per_atom_complete.to_string()],
                            closed: false,
                        };
                        dooot.push(Dooot::FarmUser(user_farm_dooot));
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
                    88 => {
                        let farm = RaydiumFarmLedgerV3_1::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: 0,
                            reward_atoms_pending: vec![],
                            reward_atoms_per_atom_complete: vec!["0".to_string()],  
                            closed: true,
                        };
                        dooot.push(Dooot::FarmUser(user_farm_dooot));
                    }
                    232 => {
                        let farm = RaydiumFarmLedgerV3_2::try_from_slice(&data)?;

                        let user_farm_dooot = FarmUserDooot {
                            time,
                            farm_pubkey: farm.id.to_string(),
                            user_pubkey: farm.owner.to_string(),
                            qty_staked: 0,
                            reward_atoms_pending: vec![], 
                            reward_atoms_per_atom_complete: vec!["0".to_string()],
                            closed: true,
                        };
                        dooot.push(Dooot::FarmUser(user_farm_dooot));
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

impl StateSource for RaydiumFarmsV3 {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let raydium_pk = RAYDIUM_FARM_PROGRAM_ID_V3.parse::<Pubkey>()?;
        let raydium_accts_iter = acct_provider.program_accounts(raydium_pk, None);

        let mut raydium_farm_lookup: HashMap<Pubkey, RaydiumFarmStateV3> = HashMap::new();
        let mut vault_info_lookup: HashMap<Pubkey, (String, u64)> = HashMap::new();
        let mut vault_accounts = HashSet::new();


        for acct in raydium_accts_iter {
            let pk = acct.pubkey;
            let data = acct.account.data();
            match data.len() {
                200 => {
                    let farm = RaydiumFarmStateV3::try_from_slice(&data)?;
                    raydium_farm_lookup.insert(pk, farm.clone());
                    vault_accounts.insert(farm.lp_vault);
                    vault_accounts.insert(farm.reward_vault);
                }
                88 => {
                    let farm = RaydiumFarmLedgerV3_1::try_from_slice(&data)?;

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
                232 => {
                    let farm = RaydiumFarmLedgerV3_2::try_from_slice(&data)?;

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
                program_pubkey: RAYDIUM_FARM_PROGRAM_ID_V3.to_string(),
                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                    mint: vault_info_lookup.get(&farm_info.lp_vault).unwrap().0.clone(),
                    vault: farm_info.lp_vault.to_string(),
                }],
                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                    mint: vault_info_lookup.get(&farm_info.reward_vault).unwrap().0.clone(),
                    vault: farm_info.reward_vault.to_string(),
                }],
            });
            tx.send(farm_info_dooot)?;

            let total_qty_staked = vault_info_lookup.get(&farm_info.lp_vault).unwrap().1;
            
            let global_farm_dooot = Dooot::FarmGlobal(FarmGlobalDooot {
                time,
                per_unit_type: 0, // per slot
                farm_pubkey: farm_pk.to_string(),
                last_updated: farm_info.last_slot,
                reward_end: None,
                reward_rates: vec![farm_info.per_slot_reward],
                reward_atoms_per_atom_stored: vec![farm_info.per_share_reward.to_string()],
                total_qty_staked,
            });
            tx.send(global_farm_dooot)?;
        }
        
        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "RaydiumFarmsV3"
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
    async fn test_extract_farm_info() {
        let file = fs::read_to_string("./tests/raydium/farms/deposit_v3_2.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = RaydiumFarmsV3 {};
        let (step_utils, cache) = init_test_extras_bare().await;

        let mut dooots = vec![];
        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_extract_farm_info_2() {
        let file = fs::read_to_string("./tests/raydium/farms/withdraw_all_and_claim_v3.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = RaydiumFarmsV3 {};
        let (step_utils, cache) = init_test_extras_bare().await;

        let mut dooots = vec![];
        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();
    }

        #[tokio::test]
        async fn test_harvest_rewards_v3() {
            let file = fs::read_to_string("./tests/raydium/farms/harvest_v3.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = RaydiumFarmsV3 {};
        let (step_utils, cache) = init_test_extras_bare().await;

        let mut dooots = vec![];
        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();
    }
}


/// all these layouts taken from these links:
/// -> https://github.com/raydium-io/raydium-sdk/blob/master/src/farm/layout.ts
/// -> https://github.com/step-finance/step-common/blob/master/packages/farms/src/lib/info/raydium/layout.ts
#[derive(Debug, BorshDeserialize, BorshSerialize, Clone)]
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
