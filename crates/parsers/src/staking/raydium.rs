use std::sync::Arc;

use solana_sdk::pubkey::Pubkey;
use std::convert::TryInto;

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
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

                if let Some(data) = acct.unpack_post_datum()? {
                    if !acct.datum_changed {
                        continue;
                    }

                    //todo: let was_created = acct.pre_datum.is_none();
                    let account_size = data.len();

                    let farm_layout = match account_size {
                        192 => {
                            println!("Parsing as V3 layout");
                            RaydiumFarmLayout::V3(
                                RaydiumFarmLayoutV3::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        200 => {
                            println!("Parsing as V3 layout length 200");
                            RaydiumFarmLayout::V3(
                                RaydiumFarmLayoutV3::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        88 => {
                            println!("Parsing as V3_1 layout");
                            RaydiumFarmLayout::V3_1(
                                RaydiumFarmLedgerLayoutV3_1::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        96 => {
                            println!("Parsing as V5_1 layout");
                            RaydiumFarmLayout::V5_1(
                                RaydiumFarmLedgerLayoutV5_1::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        224 => {
                            println!("Parsing as V5 layout");
                            RaydiumFarmLayout::V5(
                                RaydiumFarmLayoutV5::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        232 => {
                            println!("Parsing as V3_2 layout");
                            RaydiumFarmLayout::V3_2(
                                RaydiumFarmLedgerLayoutV3_2::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        248 => {
                            println!("Parsing as V5_2 layout");
                            RaydiumFarmLayout::V5_2(
                                RaydiumFarmLedgerLayoutV5_2::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        296 => {
                            println!("Parsing as V6_1 layout");
                            RaydiumFarmLayout::V6_1(
                                RaydiumFarmLedgerLayoutV6_1::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            )
                        }
                        1984 => {
                            println!("Parsing as V6 layout");
                            RaydiumFarmLayout::V6(Box::from(
                                RaydiumFarmLayoutV6::deserialize(&mut &data[..])
                                    .map_err(|e| anyhow::anyhow!("failed to parse: {:?}", e))?,
                            ))
                        }
                        _ => {
                            println!("Unknown account size: {}", account_size);
                            continue;
                        }
                    };

                    match farm_layout {
                        RaydiumFarmLayout::V3(result) => {
                            println!("Parsing as V3 layout, result: {:#?}", result);
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_lp_token_account.to_string())?
                                .mint;
                            let reward_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_reward_token_account.to_string())?
                                .mint;
                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.pool_lp_token_account.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: reward_token_mint,
                                    vault: result.pool_reward_token_account.to_string(),
                                }],
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.last_block)),
                                reward_rates: vec![Decimal::from(result.reward_per_block)],
                                reward_tokens_per_token_stored: vec![Decimal::from(
                                    result.reward_per_share_net,
                                )],
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_per_share_net = Decimal::from(result.reward_per_share_net);
                            let total_reward = Decimal::from(result.total_reward);
                            let pool_reward_token_account_balance = txn
                                .get_post_token_account_balance(&result.pool_reward_token_account.to_string())?
                                .context("failed to get claimed rewards")?; // TODO: or extract from transaction?
                            let claimed_rewards = total_reward - Decimal::from(pool_reward_token_account_balance);

                            let pending_rewards = (reward_per_share_net * total_reward - claimed_rewards).max(Decimal::ZERO);

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None,
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![Decimal::from(result.total_reward)],
                                reward_tokens_pending: vec![pending_rewards],
                                reward_tokens_complete: vec![claimed_rewards],
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V3_1(result) => {
                            println!("Parsing as V3_1 layout, result: {:#?}", result);
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.id.to_string())?
                                .mint;
                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.id.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: String::from(""),
                                    vault: String::from(""),
                                }], // todo: reward token vaults??
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));
                            let previous_slot = 0; // todo: do u have prev slot????
                            let deposited = Decimal::from(result.deposited);
                            let reward_debts = Decimal::from(result.reward_debts[0]);

                            let reward_rate =
                                if Decimal::from(result.state) > Decimal::from(previous_slot) {
                                    (deposited - reward_debts) / Decimal::from(result.state)
                                        - Decimal::from(previous_slot)
                                } else {
                                    Decimal::ZERO
                                };
                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.state)), //todo: is this correct?
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: vec![reward_debts],
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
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
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V3_2(result) => {
                            println!("Parsing as V3_2 layout, result: {:#?}", result);

                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.id.to_string())?
                                .mint;
                            println!("Deposit token mint: {:#?}", deposit_token_mint);

                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.id.to_string(),
                                }],
                                reward_token_vaults: vec![], // TODO: Populate this if reward token vaults are available
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let reward_rate = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .sum::<Decimal>();

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.state)),
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: result
                                    .reward_debts
                                    .iter()
                                    .map(|&debt| Decimal::from(debt))
                                    .collect(),
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_tokens_pending: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| {
                                    (Decimal::from(result.deposited) - Decimal::from(debt)).max(Decimal::ZERO)
                                })
                                .collect();

                            let reward_tokens_complete: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .collect();

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(result.state)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![Decimal::from(result.deposited)],
                                reward_tokens_pending,
                                reward_tokens_complete,
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V5(result) => {
                            println!("Parsing as V5 layout, result: {:#?}", result);
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.pool_lp_token_account.to_string())?
                                .mint;
                            let reward_token_mint = txn
                                .get_token_account_data_by_key(
                                    &result.pool_reward_token_account.to_string(),
                                )?
                                .mint;
                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.pool_lp_token_account.to_string(),
                                }],
                                reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: reward_token_mint,
                                    vault: result.pool_reward_token_account.to_string(),
                                }],
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.last_block)),
                                reward_rates: vec![Decimal::from(result.per_block)],
                                reward_tokens_per_token_stored: vec![Decimal::from(
                                    result.per_share,
                                )],
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_per_share = result.per_share;
                            let reward_per_share_b = result.per_share_b;
                            let deposited = result.total_reward;
                            let deposited_b = result.total_reward;
                            let pool_reward_token_account_balance = txn
                                .get_post_token_account_balance(&result.pool_reward_token_account.to_string())?
                                .context("failed to get claimed rewards")?; //todo: or extract from transaction?
                            let pool_reward_token_account_balance_b = txn
                                .get_post_token_account_balance(
                                    &result.pool_reward_token_account_b.to_string(),
                                )?
                                .context("failed to get claimed rewards")?; //todo: or extract from transaction?
                            let claimed_rewards =
                                result.total_reward - pool_reward_token_account_balance;
                            let claimed_rewards_b =
                                result.total_reward_b - pool_reward_token_account_balance_b;
                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None,
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![deposited.into(), deposited_b.into()],
                                reward_tokens_pending: vec![
                                    (Decimal::from(
                                        reward_per_share * deposited as u128
                                            - claimed_rewards as u128,
                                    ))
                                    .max(Decimal::ZERO),
                                    (Decimal::from(
                                        reward_per_share_b * deposited_b as u128
                                            - claimed_rewards_b as u128,
                                    ))
                                    .max(Decimal::ZERO),
                                ],
                                reward_tokens_complete: vec![
                                    claimed_rewards.into(),
                                    claimed_rewards_b.into(),
                                ],
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V5_1(result) => {
                            println!("Parsing as V5_1 layout, result: {:#?}", result);
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.id.to_string())?
                                .mint;

                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.id.to_string(),
                                }],
                                reward_token_vaults: vec![], // todo: where to get reward token vaults from?
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let reward_rate = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .sum::<Decimal>();

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: None, // todo: is it result.state?
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: result
                                    .reward_debts
                                    .iter()
                                    .map(|&debt| Decimal::from(debt))
                                    .collect(),
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_debt = Decimal::from(result.reward_debts[0]);
                            let deposited = Decimal::from(result.deposited);

                            let reward_tokens_pending =
                                vec![(deposited - reward_debt).max(Decimal::ZERO)];
                            let reward_tokens_complete = vec![reward_debt];

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None, // todo: result.state?
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![deposited],
                                reward_tokens_pending,
                                reward_tokens_complete,
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V5_2(result) => {
                            println!("Parsing as V5_2 layout, result: {:#?}", result);

                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.id.to_string())?
                                .mint;

                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.id.to_string(),
                                }],
                                reward_token_vaults: vec![], // TODO: Populate this if reward token vaults are available
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let reward_rate = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .sum::<Decimal>();

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.state)),
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: result
                                    .reward_debts
                                    .iter()
                                    .map(|&debt| Decimal::from(debt))
                                    .collect(),
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_tokens_pending: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| {
                                    (Decimal::from(result.deposited) - Decimal::from(debt)).max(Decimal::ZERO)
                                })
                                .collect();

                            let reward_tokens_complete: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .collect();

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(result.state)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![Decimal::from(result.deposited)],
                                reward_tokens_pending,
                                reward_tokens_complete,
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }                        RaydiumFarmLayout::V6(result) => {
                            println!("Parsing as V6 layout, result: {:#?}", result);
                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: result.lp_mint.to_string(),
                                    vault: result.lp_vault.to_string(),
                                }],
                                reward_token_vaults: result
                                    .reward_infos
                                    .iter()
                                    .filter(|info| info.reward_state != 0) // Only include active rewards
                                    .map(|info| FarmInfoUnderlyingMintVault {
                                        mint: info.reward_mint.to_string(),
                                        vault: info.reward_vault.to_string(),
                                    })
                                    .collect(),
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let global_farm_dooot = GFarmStateDooot {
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
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: None,
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.creator.to_string(),
                                token_deposits: vec![Decimal::from(result.reward_multiplier)],
                                reward_tokens_pending: result
                                    .reward_infos
                                    .iter()
                                    .map(|info| {
                                        let pending = Decimal::from(info.acc_reward_per_share)
                                            * Decimal::from(result.reward_multiplier)
                                            - Decimal::from(info.reward_claimed);
                                        pending.max(Decimal::ZERO)
                                    })
                                    .collect(),
                                reward_tokens_complete: result
                                    .reward_infos
                                    .iter()
                                    .map(|info| Decimal::from(info.reward_claimed))
                                    .collect(),
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        RaydiumFarmLayout::V6_1(result) => {
                            println!("Parsing as V6_1 layout, result: {:#?}", result);
                            let deposit_token_mint = txn
                                .get_token_account_data_by_key(&result.id.to_string())?
                                .mint;

                            let farm_info_dooot = FarmInfoDooot {
                                farm_pubkey: acct.pubkey.to_string(),
                                program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
                                deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                                    mint: deposit_token_mint,
                                    vault: result.id.to_string(),
                                }],
                                reward_token_vaults: result
                                    .reward_debts
                                    .iter()
                                    .enumerate()
                                    .map(|(i, &reward_debt)| FarmInfoUnderlyingMintVault {
                                        mint: format!("reward_mint_{}", i),   // todo: from where?
                                        vault: format!("reward_vault_{}", i), // todo: from where?
                                    })
                                    .collect(),
                            };
                            println!("FarmInfoDooot: {:#?}", farm_info_dooot);
                            dooot.push(Dooot::FarmInfo(farm_info_dooot));

                            let previous_slot = 0; // todo: do we have these
                            let deposited = Decimal::from(result.deposited);
                            let reward_debts = Decimal::from(result.reward_debts[0]);

                            let reward_rate = if Decimal::from(result.state)
                                > Decimal::from(previous_slot)
                            {
                                (deposited - reward_debts)
                                    / (Decimal::from(result.state) - Decimal::from(previous_slot))
                            } else {
                                Decimal::ZERO
                            };

                            let global_farm_dooot = GFarmStateDooot {
                                time,
                                farm_pubkey: acct.pubkey.to_string(),
                                last_updated_slot: Some(Decimal::from(result.state)),
                                reward_rates: vec![reward_rate],
                                reward_tokens_per_token_stored: result
                                    .reward_debts
                                    .iter()
                                    .map(|&debt| Decimal::from(debt))
                                    .collect(),
                            };
                            println!("GFarmStateDooot: {:#?}", global_farm_dooot);
                            dooot.push(Dooot::FarmGState(global_farm_dooot));

                            let reward_tokens_pending: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| {
                                    (Decimal::from(result.deposited) - Decimal::from(debt))
                                        .max(Decimal::ZERO)
                                })
                                .collect();

                            let reward_tokens_complete: Vec<Decimal> = result
                                .reward_debts
                                .iter()
                                .map(|&debt| Decimal::from(debt))
                                .collect();

                            let user_farm_dooot = UFarmStateDooot {
                                time,
                                last_updated_slot: Some(Decimal::from(result.state)),
                                farm_pubkey: acct.pubkey.to_string(),
                                user_pubkey: result.owner.to_string(),
                                token_deposits: vec![Decimal::from(result.deposited)],
                                reward_tokens_pending,
                                reward_tokens_complete,
                            };
                            println!("UFarmStateDooot: {:#?}", user_farm_dooot);
                            dooot.push(Dooot::FarmUState(user_farm_dooot));
                        }
                        _ => continue,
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
//             let account_size = acct.account.data().len();
//
//             let farm_layout = match account_size {
//                 192 => {
//                     println!("Parsing as V3 layout");
//                     RaydiumFarmLayout::V3(RaydiumFarmLayoutV3::deserialize(&mut &data[..])?)
//                 }
//                 88 => {
//                     println!("Parsing as V3_1 layout");
//                     RaydiumFarmLayout::V3_1(RaydiumFarmLedgerLayoutV3_1::deserialize(
//                         &mut &data[..],
//                     )?)
//                 }
//                 96 => {
//                     println!("Parsing as V5_1 layout");
//                     RaydiumFarmLayout::V5_1(RaydiumFarmLedgerLayoutV5_1::deserialize(
//                         &mut &data[..],
//                     )?)
//                 }
//                 224 => {
//                     println!("Parsing as V5 layout");
//                     RaydiumFarmLayout::V5(RaydiumFarmLayoutV5::deserialize(&mut &data[..])?)
//                 }
//                 232 => {
//                     println!("Parsing as V3_2 layout");
//                     RaydiumFarmLayout::V3_2(RaydiumFarmLedgerLayoutV3_2::deserialize(
//                         &mut &data[..],
//                     )?)
//                 }
//                 248 => {
//                     println!("Parsing as V5_2 layout");
//                     RaydiumFarmLayout::V5_2(RaydiumFarmLedgerLayoutV5_2::deserialize(
//                         &mut &data[..],
//                     )?)
//                 }
//                 296 => {
//                     println!("Parsing as V6_1 layout");
//                     RaydiumFarmLayout::V6_1(RaydiumFarmLedgerLayoutV6_1::deserialize(
//                         &mut &data[..],
//                     )?)
//                 }
//                 1984 => {
//                     println!("Parsing as V6 layout");
//                     RaydiumFarmLayout::V6(Box::from(RaydiumFarmLayoutV6::deserialize(
//                         &mut &data[..],
//                     )?))
//                 }
//                 _ => {
//                     println!("Unknown account size: {}", account_size);
//                     continue;
//                 }
//             };
//
//             match farm_layout {
//                 RaydiumFarmLayout::V3(result) => {
//                     let deposit_token_mint = txn
//                         .get_token_account_data_by_key(&result.pool_lp_token_account)?
//                         .mint;
//                     let reward_token_mint = txn
//                         .get_token_account_data_by_key(&result.pool_reward_token_account)?
//                         .mint;
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: deposit_token_mint,
//                             vault: result.pool_lp_token_account.clone(),
//                         }],
//                         reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: reward_token_mint,
//                             vault: result.pool_reward_token_account.clone(),
//                         }],
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         reward_rates: vec![Decimal::from(result.reward_per_block)],
//                         reward_tokens_per_token_stored: vec![Decimal::from(
//                             result.reward_per_share_net,
//                         )],
//                     };
//                     let _ = tx.send(Dooot::FarmGState(global_farm_dooot));
//
//                     let reward_per_share_net = result.reward_per_share_net;
//                     let total_reward = result.total_reward;
//                     let pool_reward_token_account_balance = txn
//                         .get_post_token_account_balance(&result.pool_reward_token_account)?
//                         .context("failed to get claimed rewards")?; //todo: or extract from transaction?
//                     let claimed_rewards = total_reward - pool_reward_token_account_balance;
//
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: None,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.to_string(),
//                         token_deposits: vec![Decimal::from(result.total_reward)],
//                         reward_tokens_pending: vec![Decimal::from(
//                             reward_per_share_net * total_reward - claimed_rewards,
//                         )
//                             .max(Decimal::ZERO)],
//                         reward_tokens_complete: vec![claimed_rewards.into()],
//                     };
//                     let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 RaydiumFarmLayout::V3_1(result) => {
//                     let deposit_token_mint = txn
//                         .get_token_account_data_by_key(&result.id.to_string())?
//                         .mint;
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: deposit_token_mint,
//                             vault: result.id.to_string(),
//                         }],
//                         reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: String::from(""),
//                             vault: String::from(""),
//                         }], // todo: reward token vaults??
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//                     let previous_slot = 0; // todo: do u have prev slot????
//                     let deposited = Decimal::from(result.deposited);
//                     let reward_debts = Decimal::from(result.reward_debts[0]);
//
//                     let reward_rate =
//                         if Decimal::from(result.state) > Decimal::from(previous_slot) {
//                             (deposited - reward_debts) / Decimal::from(result.state)
//                                 - Decimal::from(previous_slot)
//                         } else {
//                             Decimal::ZERO
//                         };
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.state)), //todo: is this correct?
//                         reward_rates: vec![reward_rate],
//                         reward_tokens_per_token_stored: vec![reward_debts],
//                     };
//                     let _ = tx.send(Dooot::FarmGState(global_farm_dooot));
//
//                     let reward_debt = Decimal::from(result.reward_debts[0]);
//                     let deposited = Decimal::from(result.deposited);
//
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: None,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.to_string(),
//                         token_deposits: vec![deposited],
//                         reward_tokens_pending: vec![
//                             (deposited - reward_debt).max(Decimal::ZERO)
//                         ],
//                         reward_tokens_complete: vec![reward_debt],
//                     };
//                     let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 RaydiumFarmLayout::V5(result) => {
//                     let deposit_token_mint = txn
//                         .get_token_account_data_by_key(&result.pool_lp_token_account)?
//                         .mint;
//                     let reward_token_mint = txn
//                         .get_token_account_data_by_key(
//                             &result.pool_reward_token_account.clone(),
//                         )?
//                         .mint;
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: deposit_token_mint,
//                             vault: result.pool_lp_token_account,
//                         }],
//                         reward_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: reward_token_mint,
//                             vault: result.pool_reward_token_account.clone(),
//                         }],
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.last_block)),
//                         reward_rates: vec![Decimal::from(result.per_block)],
//                         reward_tokens_per_token_stored: vec![Decimal::from(
//                             result.per_share,
//                         )],
//                     };
//                     let _ = tx.send(Dooot::FarmGState(global_farm_dooot));
//
//                     let reward_per_share = result.per_share;
//                     let reward_per_share_b = result.per_share_b;
//                     let deposited = result.total_reward;
//                     let deposited_b = result.total_reward;
//                     let pool_reward_token_account_balance = txn
//                         .get_post_token_account_balance(&result.pool_reward_token_account)?
//                         .context("failed to get claimed rewards")?; //todo: or extract from transaction?
//                     let pool_reward_token_account_balance_b = txn
//                         .get_post_token_account_balance(
//                             &result.pool_reward_token_account_b,
//                         )?
//                         .context("failed to get claimed rewards")?; //todo: or extract from transaction?
//                     let claimed_rewards =
//                         result.total_reward - pool_reward_token_account_balance;
//                     let claimed_rewards_b =
//                         result.total_reward_b - pool_reward_token_account_balance_b;
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: None,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.to_string(),
//                         token_deposits: vec![deposited.into(), deposited_b.into()],
//                         reward_tokens_pending: vec![
//                             (Decimal::from(
//                                 reward_per_share * deposited as u128
//                                     - claimed_rewards as u128,
//                             ))
//                                 .max(Decimal::ZERO),
//                             (Decimal::from(
//                                 reward_per_share_b * deposited_b as u128
//                                     - claimed_rewards_b as u128,
//                             ))
//                                 .max(Decimal::ZERO),
//                         ],
//                         reward_tokens_complete: vec![
//                             claimed_rewards.into(),
//                             claimed_rewards_b.into(),
//                         ],
//                     };
//                     let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 RaydiumFarmLayout::V5_1(result) => {
//                     let deposit_token_mint = txn
//                         .get_token_account_data_by_key(&result.id.to_string())?
//                         .mint;
//
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: deposit_token_mint,
//                             vault: result.id.to_string(),
//                         }],
//                         reward_token_vaults: vec![], // todo: where to get reward token vaults from?
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//
//                     let reward_rate = result
//                         .reward_debts
//                         .iter()
//                         .map(|&debt| Decimal::from(debt))
//                         .sum::<Decimal>();
//
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: None, // todo: is it result.state?
//                         reward_rates: vec![reward_rate],
//                         reward_tokens_per_token_stored: result
//                             .reward_debts
//                             .iter()
//                             .map(|&debt| Decimal::from(debt))
//                             .collect(),
//                     };
//                     let _ = tx.send(global_farm_dooot);
//
//                     let reward_debt = Decimal::from(result.reward_debts[0]);
//                     let deposited = Decimal::from(result.deposited);
//
//                     let reward_tokens_pending =
//                         vec![(deposited - reward_debt).max(Decimal::ZERO)];
//                     let reward_tokens_complete = vec![reward_debt];
//
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: None, // todo: result.state?
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.to_string(),
//                         token_deposits: vec![deposited],
//                         reward_tokens_pending,
//                         reward_tokens_complete,
//                     };
//                     let _= tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 RaydiumFarmLayout::V6(result) => {
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: result.lp_mint.clone(),
//                             vault: result.lp_vault.clone(),
//                         }],
//                         reward_token_vaults: result
//                             .reward_infos
//                             .iter()
//                             .filter(|info| info.reward_state != 0) // Only include active rewards
//                             .map(|info| FarmInfoUnderlyingMintVault {
//                                 mint: info.reward_mint.clone(),
//                                 vault: info.reward_vault.clone(),
//                             })
//                             .collect(),
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: Some(Decimal::from(
//                             result.reward_infos[0].reward_last_update_time,
//                         )),
//                         reward_rates: result
//                             .reward_infos
//                             .iter()
//                             .map(|info| Decimal::from(info.reward_per_second))
//                             .collect(),
//                         reward_tokens_per_token_stored: result
//                             .reward_infos
//                             .iter()
//                             .map(|info| Decimal::from(info.acc_reward_per_share))
//                             .collect(),
//                     };
//                     let _= tx.send(Dooot::FarmGState(global_farm_dooot));
//
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: None,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.creator.clone(),
//                         token_deposits: vec![Decimal::from(result.reward_multiplier)],
//                         reward_tokens_pending: result
//                             .reward_infos
//                             .iter()
//                             .map(|info| {
//                                 let pending = Decimal::from(info.acc_reward_per_share)
//                                     * Decimal::from(result.reward_multiplier)
//                                     - Decimal::from(info.reward_claimed);
//                                 pending.max(Decimal::ZERO)
//                             })
//                             .collect(),
//                         reward_tokens_complete: result
//                             .reward_infos
//                             .iter()
//                             .map(|info| Decimal::from(info.reward_claimed))
//                             .collect(),
//                     };
//                     let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 RaydiumFarmLayout::V6_1(result) => {
//                     let deposit_token_mint = txn
//                         .get_token_account_data_by_key(&result.id.to_string())?
//                         .mint;
//
//                     let farm_info_dooot = FarmInfoDooot {
//                         farm_pubkey: acct.pubkey.to_string(),
//                         program_pubkey: RAYDIUM_STAKING_PROGRAM_ID.to_string(),
//                         deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
//                             mint: deposit_token_mint,
//                             vault: result.id.to_string(),
//                         }],
//                         reward_token_vaults: result
//                             .reward_debts
//                             .iter()
//                             .enumerate()
//                             .map(|(i, &reward_debt)| FarmInfoUnderlyingMintVault {
//                                 mint: format!("reward_mint_{}", i),   // todo: from where?
//                                 vault: format!("reward_vault_{}", i), // todo: from where?
//                             })
//                             .collect(),
//                     };
//                     let _ = tx.send(Dooot::FarmInfo(farm_info_dooot));
//                     let previous_slot = 0; // todo: do we have these
//                     let deposited = Decimal::from(result.deposited);
//                     let reward_debts = Decimal::from(result.reward_debts[0]);
//
//                     let reward_rate = if Decimal::from(result.state)
//                         > Decimal::from(previous_slot)
//                     {
//                         (deposited - reward_debts)
//                             / (Decimal::from(result.state) - Decimal::from(previous_slot))
//                     } else {
//                         Decimal::ZERO
//                     };
//
//                     let global_farm_dooot = GFarmStateDooot {
//                         time,
//                         farm_pubkey: acct.pubkey.to_string(),
//                         last_updated_slot: Some(Decimal::from(result.state)),
//                         reward_rates: vec![reward_rate],
//                         reward_tokens_per_token_stored: result
//                             .reward_debts
//                             .iter()
//                             .map(|&debt| Decimal::from(debt))
//                             .collect(),
//                     };
//                     let _ = tx.send(Dooot::FarmGState(global_farm_dooot));
//
//                     let reward_tokens_pending: Vec<Decimal> = result
//                         .reward_debts
//                         .iter()
//                         .map(|&debt| {
//                             (Decimal::from(result.deposited) - Decimal::from(debt))
//                                 .max(Decimal::ZERO)
//                         })
//                         .collect();
//
//                     let reward_tokens_complete: Vec<Decimal> = result
//                         .reward_debts
//                         .iter()
//                         .map(|&debt| Decimal::from(debt))
//                         .collect();
//
//                     let user_farm_dooot = UFarmStateDooot {
//                         time,
//                         last_updated_slot: Some(Decimal::from(result.state)),
//                         farm_pubkey: acct.pubkey.to_string(),
//                         user_pubkey: result.owner.to_string(),
//                         token_deposits: vec![Decimal::from(result.deposited)],
//                         reward_tokens_pending,
//                         reward_tokens_complete,
//                     };
//                     let _ = tx.send(Dooot::FarmUState(user_farm_dooot));
//                 }
//                 _ => {
//                     println!(
//                         "Unsupported layout or incomplete implementation for this layout."
//                     );
//                 }
//             }
//             }
//         }
//     fn get_name(&self) -> &'static str {
//         "RayStaking"
//     }
// }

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
pub struct RaydiumRealFarmStateLayoutV3 {
    pub state: u64,             // 8 bytes
    pub nonce: u64,             // 8 bytes
    pub lp_vault: Pubkey,       // 32 bytes
    pub reward_vault: Pubkey,   // 32 bytes
    pub padding_1: Pubkey,      // 32 bytes
    pub padding_2: Pubkey,      // 32 bytes
    pub unused_1: u64,          // 8 bytes
    pub unused_2: u64,          // 8 bytes
    pub total_reward: u64,      // 8 bytes
    pub per_share_reward: u128, // 16 bytes
    pub last_slot: u64,         // 8 bytes
    pub per_slot_reward: u64,   // 8 bytes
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
#[derive(Debug)]
pub enum RaydiumFarmLayout {
    V3(RaydiumFarmLayoutV3),
    V3_1(RaydiumFarmLedgerLayoutV3_1),
    V3_2(RaydiumFarmLedgerLayoutV3_2),
    V5(RaydiumFarmLayoutV5),
    V5_1(RaydiumFarmLedgerLayoutV5_1),
    V5_2(RaydiumFarmLedgerLayoutV5_2),
    V6(Box<RaydiumFarmLayoutV6>),
    V6_1(RaydiumFarmLedgerLayoutV6_1),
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
