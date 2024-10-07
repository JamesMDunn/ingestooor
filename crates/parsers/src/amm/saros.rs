use anyhow::{anyhow, Result};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;

use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use step_ingestooor_sdk::dooot::{
    LPInfoGStateDooot, LPInfoUnderlyingMintVault, LiquidityChangeEventDooot, MintUnderlyingDooot,
    SwapDooot,
};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{convert_blocktime_to_micros, get_program_id_of_ix};

use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;

use step_ingestooor_sdk::trait_defs::pod_types::RefFromByteRef;

use step_ingestooor_sdk::{
    dooot::Dooot,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
};
use tokio::sync::Mutex;

use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct Saros;
pub const SAROS_SWAP_PROGRAM: &str = "SSwapUtytfBdBn1b9NUGG6foMVPtcWgpRU32HToDUZr";

#[derive(Debug)]
pub struct SarosPoolInfo {
    pub token_a: String,
    pub token_b: String,
    pub pool_mint: String,
    pub token_a_mint: String,
    pub token_b_mint: String,
}
impl Saros {
    fn get_info_from_acct_data(data: &[u8]) -> Result<SarosPoolInfo> {
        let info_slice = &data[35..];
        let token_a = Pubkey::from_bytes(&info_slice[0..32])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        let token_b = Pubkey::from_bytes(&info_slice[32..64])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        let pool_mint = Pubkey::from_bytes(&info_slice[64..96])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        let token_a_mint = Pubkey::from_bytes(&info_slice[96..128])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;
        let token_b_mint = Pubkey::from_bytes(&info_slice[128..160])
            .map(|pk| pk.to_string())
            .map_err(|e| anyhow!(e))?;

        Ok(SarosPoolInfo {
            token_a,
            token_b,
            pool_mint,
            token_a_mint,
            token_b_mint,
        })
    }

    pub async fn get_lp_mint_supply<'a>(
        txn: &'a impl TransactionLike,
        cache: Arc<Mutex<impl CacheLike + 'a>>,
        mint: &'a str,
    ) -> (Option<u64>, Option<u64>) {
        let supply_from_accts_after = txn
            .get_account_data_after(mint)
            .ok()
            .and_then(|bytes| bytes)
            .and_then(|bytes| {
                bytes
                    .get(36..44)
                    .map(|b| b.try_into())
                    .transpose()
                    .ok()
                    .and_then(|b| b)
                    .map(u64::from_le_bytes)
            });

        let supply_from_accts_before = txn
            .get_account_data_before(mint)
            .ok()
            .and_then(|bytes| bytes)
            .and_then(|bytes| {
                bytes
                    .get(36..44)
                    .map(|b| b.try_into())
                    .transpose()
                    .ok()
                    .and_then(|b| b)
                    .map(u64::from_le_bytes)
            });

        let mut cache = cache.lock().await;
        let supply_cache_key = Self::get_supply_cache_key(mint);

        if let Some(supply_after) = supply_from_accts_after {
            cache
                .set(
                    &supply_cache_key,
                    supply_after,
                    txn.get_block_time().and_utc().timestamp(),
                    None,
                )
                .await
                .ok();
        }

        let supply_after_cached = if supply_from_accts_after.is_none() {
            cache
                .get::<Option<u64>, String>(supply_cache_key)
                .await
                .inspect_err(|e| log::error!("{e}"))
                .ok()
                .flatten()
        } else {
            supply_from_accts_after
        };

        (supply_from_accts_before, supply_after_cached)
    }

    pub fn get_supply_cache_key(mint: &str) -> String {
        format!("saros_lp_supply_{}", mint)
    }
}

#[async_trait]
impl TransactionParserTrait for Saros {
    fn get_name(&self) -> &'static str {
        "SarosProgram"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SAROS_SWAP_PROGRAM.to_string(),
        )]
    }

    // async fn invoke(
    //     &self,
    //     decoded_transaction: &impl TransactionLike,
    //     dooot: &mut Vec<Dooot>,
    //     cache: Arc<Mutex<impl CacheLike>>,
    //     _connection: RpcInstance,
    //     _step_utils: &StepUtils,
    // ) -> anyhow::Result<()> {
    //     let time = decoded_transaction.get_block_time();

    //     let accts: Vec<_> = decoded_transaction
    //         .iter_accounts()
    //         .filter(|a| {
    //             a.owner_program
    //                 .is_some_and(|program| program == SAROS_SWAP_PROGRAM)
    //         })
    //         .collect();

    //     for acct in accts {
    //         let Some(post) = acct.unpack_post_datum()? else {
    //             log::warn!("empty saros post datum");
    //             continue;
    //         };

    //         if post.len() != 324 {
    //             log::warn!("saros post datum has unexpected length {:?}", post.len());
    //             continue;
    //         }

    //         let pool_id = acct.pubkey;

    //         let SarosPoolInfo {
    //             token_a,
    //             token_b,
    //             pool_mint,
    //             token_a_mint,
    //             token_b_mint,
    //         } = Saros::get_info_from_acct_data(&post)?;

    //         let was_created = acct.pre_datum.is_none();
    //         if was_created {
    //             let lp_info = Dooot::LPInfoGState(LPInfoGStateDooot {
    //                 curve_type: step_ingestooor_sdk::dooot::CurveType::ConstantProduct,
    //                 lp_mint: Some(pool_mint.clone()),
    //                 pool: pool_id.into(),
    //                 program: SAROS_SWAP_PROGRAM.into(),
    //                 underlyings: vec![
    //                     LPInfoUnderlyingMintVault {
    //                         mint: token_a_mint.clone(),
    //                         vault: token_a.clone(),
    //                     },
    //                     LPInfoUnderlyingMintVault {
    //                         mint: token_b_mint.clone(),
    //                         vault: token_b.clone(),
    //                     },
    //                 ],
    //             });

    //             dooot.push(lp_info);
    //         }

    //         let (supply_before, supply_after) =
    //             Self::get_lp_mint_supply(decoded_transaction, cache.clone(), &pool_mint).await;

    //         let vault_a_pre = decoded_transaction
    //             .get_pre_token_account_balance(&token_a.to_string())?
    //             .ok_or_else(|| anyhow!("saros - pre token a balance not found"))?;

    //         let vault_a_post = decoded_transaction
    //             .get_post_token_account_balance(&token_a.to_string())?
    //             .ok_or_else(|| anyhow!("saros - post token a balance not found"))?;

    //         let vault_b_pre = decoded_transaction
    //             .get_pre_token_account_balance(&token_b.to_string())?
    //             .ok_or_else(|| anyhow!("saros - pre token b balance not found"))?;
    //         let vault_b_post = decoded_transaction
    //             .get_post_token_account_balance(&token_b.to_string())?
    //             .ok_or_else(|| anyhow!("saros - post token b balance not found"))?;

    //         let lp_supply_changed = supply_before != supply_after;
    //         let vault_a_changed = vault_a_pre != vault_a_post;
    //         let vault_a_change = vault_a_post - vault_a_pre;
    //         let vault_b_changed = vault_b_pre != vault_b_post;
    //         let vault_b_change = vault_b_post as i128 - vault_b_pre as i128;

    //         if lp_supply_changed || vault_a_changed || vault_b_changed {
    //             let a_per_parent = (vault_a_post as f64) / (supply_after.unwrap_or(1) as f64);
    //             let b_per_parent = (vault_b_post as f64) / (supply_after.unwrap_or(1) as f64);

    //             let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
    //                 mint_pubkey: pool_mint.clone(),
    //                 platform_program_pubkey: SAROS_SWAP_PROGRAM.into(),
    //                 mints: vec![token_a_mint.clone(), token_b_mint.clone()],
    //                 total_underlying_amounts: vec![vault_a_post.into(), vault_b_post.into()],
    //                 mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
    //                 time,
    //             });

    //             dooot.push(mint_underlying_dooot);
    //         }

    //         // Handle swap and transfer amount logic
    //         let ix_tree = decoded_transaction.get_ix_tree()?;
    //         let root = ix_tree
    //             .root()
    //             .ok_or_else(|| anyhow!("Instruction tree root is None"))?;

    //         for node in root.traverse_level_order().skip(1) {
    //             if let Some(UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ix))) =
    //                 node.data()
    //             {
    //                 if ix.program_id == SAROS_SWAP_PROGRAM {
    //                     let user = &ix.accounts[2];
    //                     let ata_in = &ix.accounts[3];
    //                     let ata_out = &ix.accounts[6];
    //                     let ixs_scan = node.children().filter_map(|kid| Some(kid.data().unwrap()));

    //                     let txfer_amounts = decoded_transaction
    //                         .get_total_transfer_amounts_for_pubkey_ui_ixs(
    //                             ixs_scan,
    //                             user,
    //                             &[ata_in],
    //                             &[ata_out],
    //                         )?;

    //                     let in_amount = txfer_amounts.get_amount_in(ata_in);
    //                     let out_amount = txfer_amounts.get_amount_out(ata_out);

    //                     let swap_dooot = Dooot::Swap(SwapDooot {
    //                         time: decoded_transaction.get_block_time(),
    //                         program_pubkey: SAROS_SWAP_PROGRAM.to_string(),
    //                         swap_auth_pubkey: user.to_string(),
    //                         in_mint_pubkey: token_a_mint.clone(),
    //                         out_mint_pubkey: token_b_mint.clone(),
    //                         in_amount: in_amount.into(),
    //                         out_amount: out_amount.into(),
    //                         referring_platform_account_pubkey: None,
    //                         platform_referral_fee: None,
    //                         parent_amm_program_pubkey: None, // Update if there's a parent AMM involved
    //                         market_pubkey: Some(pool_id.to_string()),
    //                     });

    //                     dooot.push(swap_dooot);

    //                     let liq_dooot = Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
    //                         time,
    //                         owner: user.to_string(),
    //                         pool: pool_mint.clone(),
    //                         mints: vec![token_a_mint.clone(), token_b_mint.clone()],
    //                         amounts: vec![vault_a_change.into(), vault_b_change.into()],
    //                     });
    //                     dooot.push(liq_dooot);

    //                     break; // Assuming only one swap per transaction for simplicity
    //                 }
    //             }
    //         }
    //     }

    //     Ok(())
    // }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let time = decoded_transaction.get_block_time();

        let accts: Vec<_> = decoded_transaction
            .iter_accounts()
            .filter(|a| {
                a.owner_program
                    .is_some_and(|program| program == SAROS_SWAP_PROGRAM)
            })
            .collect();

        for acct in accts {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!("empty saros post datum");
                continue;
            };

            if post.len() != 324 {
                log::warn!("saros post datum has unexpected length {:?}", post.len());
                continue;
            }

            let pool_id = acct.pubkey;

            let SarosPoolInfo {
                token_a,
                token_b,
                pool_mint,
                token_a_mint,
                token_b_mint,
            } = Saros::get_info_from_acct_data(&post)?;

            let was_created = acct.pre_datum.is_none();

            if was_created {
                let lp_info = Dooot::LPInfoGState(LPInfoGStateDooot {
                    curve_type: step_ingestooor_sdk::dooot::CurveType::ConstantProduct,
                    lp_mint: Some(pool_mint.clone()),
                    pool: pool_id.into(),
                    program: SAROS_SWAP_PROGRAM.into(),
                    underlyings: vec![
                        LPInfoUnderlyingMintVault {
                            mint: token_a_mint.clone(),
                            vault: token_a.clone(),
                        },
                        LPInfoUnderlyingMintVault {
                            mint: token_b_mint.clone(),
                            vault: token_b.clone(),
                        },
                    ],
                });
                dooot.push(lp_info);
            }

            let (supply_before, supply_after) =
                Self::get_lp_mint_supply(decoded_transaction, cache.clone(), &pool_mint).await;

            let vault_a_pre = decoded_transaction
                .get_pre_token_account_balance(&token_a.to_string())?
                .ok_or_else(|| anyhow!("saros - pre token a balance not found"))?;
            let vault_a_post = decoded_transaction
                .get_post_token_account_balance(&token_a.to_string())?
                .ok_or_else(|| anyhow!("saros - post token a balance not found"))?;

            let vault_b_pre = decoded_transaction
                .get_pre_token_account_balance(&token_b.to_string())?
                .ok_or_else(|| anyhow!("saros - pre token b balance not found"))?;
            let vault_b_post = decoded_transaction
                .get_post_token_account_balance(&token_b.to_string())?
                .ok_or_else(|| anyhow!("saros - post token b balance not found"))?;

            let lp_supply_changed = supply_before != supply_after;
            let vault_a_changed = vault_a_pre != vault_a_post;
            let vault_b_changed = vault_b_pre != vault_b_post;

            if lp_supply_changed || vault_a_changed || vault_b_changed {
                let a_per_parent = (vault_a_post as f64) / (supply_after.unwrap_or(1) as f64);
                let b_per_parent = (vault_b_post as f64) / (supply_after.unwrap_or(1) as f64);

                let mint_underlying_dooot = Dooot::MintUnderlyings(MintUnderlyingDooot {
                    mint_pubkey: pool_mint.clone(),
                    platform_program_pubkey: SAROS_SWAP_PROGRAM.into(),
                    mints: vec![token_a_mint.clone(), token_b_mint.clone()],
                    total_underlying_amounts: vec![vault_a_post.into(), vault_b_post.into()],
                    mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
                    time,
                });

                dooot.push(mint_underlying_dooot);

                if lp_supply_changed {
                    let ix_tree = decoded_transaction.get_ix_tree()?;
                    let ix_iter = ix_tree.root().unwrap().traverse_level_order().skip(1);

                    for node in ix_iter {
                        if let Some(UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(
                            ix,
                        ))) = node.data()
                        {
                            if ix.program_id != SAROS_SWAP_PROGRAM {
                                continue;
                            }

                            let ix_data = bs58::decode(&ix.data).into_vec()?;

                            let Some(tag) = ix_data.first() else {
                                continue;
                            };

                            if *tag == 0 || *tag > 4 {
                                continue;
                            }

                            let user = &ix.accounts[2];
                            let pool = &ix.accounts[0];
                            let ixs_scan = node.children().filter_map(|kid| *kid.data());
                            match tag {
                                1 => {
                                    // Swap ix
                                    let parent_id = node
                                        .parent()
                                        .and_then(|p| *p.data())
                                        .and_then(get_program_id_of_ix);

                                    let ata_in = &ix.accounts[3];
                                    let ata_out = &ix.accounts[6];

                                    let ata_in_data = decoded_transaction
                                        .get_token_account_data_by_key(ata_in)?;
                                    let ata_out_data = decoded_transaction
                                        .get_token_account_data_by_key(ata_out)?;

                                    let mint_in = ata_in_data.mint;
                                    let mint_out = ata_out_data.mint;

                                    let txfer_amounts = decoded_transaction
                                        .get_total_transfer_amounts_for_pubkey_ui_ixs(
                                            ixs_scan,
                                            user,
                                            &[&mint_in],
                                            &[&mint_out],
                                        )?;

                                    let amount_in = txfer_amounts.get_amount_in(&mint_in);
                                    let amount_out = txfer_amounts.get_amount_out(&mint_out);

                                    let swap_row = Dooot::Swap(SwapDooot {
                                        time,
                                        in_amount: amount_in.into(),
                                        out_amount: amount_out.into(),
                                        in_mint_pubkey: mint_in.to_string(),
                                        out_mint_pubkey: mint_out.to_string(),
                                        program_pubkey: SAROS_SWAP_PROGRAM.to_string(),
                                        swap_auth_pubkey: user.to_string(),
                                        market_pubkey: Some(pool.to_string()),
                                        parent_amm_program_pubkey: parent_id,
                                        referring_platform_account_pubkey: None,
                                        platform_referral_fee: None,
                                    });

                                    dooot.push(swap_row);
                                }
                                2..=4 => {
                                    // Liq change
                                    let mint_a = &ix.accounts[5];
                                    let mint_b = &ix.accounts[6];
                                    let liq_row = match tag {
                                        2 => {
                                            // Deposit
                                            let txfer_amounts = decoded_transaction
                                                .get_total_transfer_amounts_for_pubkey_ui_ixs(
                                                    ixs_scan,
                                                    user,
                                                    &[mint_a, mint_b],
                                                    &[],
                                                )?;

                                            let a_in = txfer_amounts.get_amount_in(mint_a);
                                            let b_in = txfer_amounts.get_amount_in(mint_b);

                                            Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
                                                time,
                                                mints: vec![mint_a.to_string(), mint_b.to_string()],
                                                amounts: vec![a_in.into(), b_in.into()],
                                                owner: user.to_string(),
                                                pool: pool.to_string(),
                                            })
                                        }
                                        3 | 4 => {
                                            // Withdraw
                                            let txfer_amounts = decoded_transaction
                                                .get_total_transfer_amounts_for_pubkey_ui_ixs(
                                                    ixs_scan,
                                                    user,
                                                    &[],
                                                    &[mint_a, mint_b],
                                                )?;

                                            let a_out = txfer_amounts.get_amount_out(mint_a);
                                            let b_out = txfer_amounts.get_amount_out(mint_b);

                                            Dooot::LiquidityChangeEvent(LiquidityChangeEventDooot {
                                                time,
                                                mints: vec![mint_a.to_string(), mint_b.to_string()],
                                                amounts: vec![
                                                    Decimal::from(a_out) * Decimal::NEGATIVE_ONE,
                                                    Decimal::from(b_out) * Decimal::NEGATIVE_ONE,
                                                ],
                                                owner: user.to_string(),
                                                pool: pool.to_string(),
                                            })
                                        }
                                        _ => continue,
                                    };
                                    dooot.push(liq_row);
                                }
                                _ => {
                                    continue;
                                }
                            }
                            // }
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

impl StateSource for Saros {
    fn get_name(&self) -> &'static str {
        "SarosProgram"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
    ) {
        let blocktime_result =
            convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None);
        let blocktime = match blocktime_result {
            Ok(time) => time,
            Err(err) => {
                log::error!("Failed to convert blocktime: {:?}", err);
                return;
            }
        };

        let saros_pubkey = match SAROS_SWAP_PROGRAM.parse::<Pubkey>() {
            Ok(pubkey) => pubkey,
            Err(err) => {
                log::error!("Failed to parse SAROS_SWAP_PROGRAM: {:?}", err);
                return;
            }
        };

        let saros_acct = acct_provider.program_accounts(saros_pubkey, None);
        let mut saros_accounts_lookup = HashMap::new();
        let mut vault_accounts = HashSet::new();
        let mut lp_mints = HashSet::new();
        let mut balances = HashMap::new();
        let mut supply_amts = HashMap::new();

        for acct in saros_acct {
            let pk = acct.pubkey;

            let data = acct.account.data(); // 324 bytes
            if data.len() != 324 {
                log::warn!("Saros account data has unexpected length: {}", data.len());
                continue;
            }

            let pool_info_result = Saros::get_info_from_acct_data(data);
            let pool_info = match pool_info_result {
                Ok(info) => info,
                Err(err) => {
                    log::error!(
                        "Failed to get pool info from account data for account {:?}: {:?}",
                        pk,
                        err
                    );
                    continue;
                }
            };

            let a_reserve_pk = match Pubkey::from_str(&pool_info.token_a) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse token_a: {:?}", err);
                    continue;
                }
            };
            let b_reserve_pk = match Pubkey::from_str(&pool_info.token_b) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse token_b: {:?}", err);
                    continue;
                }
            };
            let lp_mint_pk = match Pubkey::from_str(&pool_info.pool_mint) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse pool_mint: {:?}", err);
                    continue;
                }
            };

            vault_accounts.insert(a_reserve_pk);
            vault_accounts.insert(b_reserve_pk);
            lp_mints.insert(lp_mint_pk);

            let lp_info_schema = Dooot::LPInfoGState(LPInfoGStateDooot {
                curve_type: step_ingestooor_sdk::dooot::CurveType::ConstantProduct,
                lp_mint: Some(pool_info.pool_mint.clone()),
                pool: pk.to_string(),
                program: SAROS_SWAP_PROGRAM.into(),
                underlyings: vec![
                    LPInfoUnderlyingMintVault {
                        mint: pool_info.token_a_mint.clone(),
                        vault: pool_info.token_a.clone(),
                    },
                    LPInfoUnderlyingMintVault {
                        mint: pool_info.token_b_mint.clone(),
                        vault: pool_info.token_b.clone(),
                    },
                ],
            });
            tx.send(lp_info_schema).unwrap();

            saros_accounts_lookup.insert(pk, pool_info);
        }

        let all_accounts_iter = acct_provider.all_accounts();
        for acct in all_accounts_iter {
            let pk = acct.pubkey;

            if vault_accounts.contains(&pk) {
                // gives nothin in here
                let data = acct.account.data();
                let amount_result = data[64..72].try_into();
                let amount = match amount_result {
                    Ok(val) => u64::from_le_bytes(val),
                    Err(err) => {
                        log::error!(
                            "Failed to extract vault account balance for {:?}: {:?}",
                            pk,
                            err
                        );
                        continue;
                    }
                };
                balances.insert(pk, amount);
            }

            if lp_mints.contains(&pk) {
                let data = acct.account.data();
                let supply_result = data[36..44].try_into();
                let supply = match supply_result {
                    Ok(val) => u64::from_le_bytes(val),
                    Err(err) => {
                        log::error!("Failed to extract LP mint supply for {:?}: {:?}", pk, err);
                        continue;
                    }
                };
                supply_amts.insert(pk, supply);
            }
        }

        for pool_info in saros_accounts_lookup.into_values() {
            let a_reserve_pk = match Pubkey::from_str(&pool_info.token_a) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse a_reserve_pk for pool_info: {:?}", err);
                    continue;
                }
            };
            let b_reserve_pk = match Pubkey::from_str(&pool_info.token_b) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse b_reserve_pk for pool_info: {:?}", err);
                    continue;
                }
            };
            let lp_mint_pk = match Pubkey::from_str(&pool_info.pool_mint) {
                Ok(pk) => pk,
                Err(err) => {
                    log::error!("Failed to parse lp_mint_pk for pool_info: {:?}", err);
                    continue;
                }
            };

            let a_reserve_amt = match balances.get(&a_reserve_pk) {
                Some(amount) => amount,
                None => {
                    log::error!("Failed to get balance for a_reserve_pk: {:?}", a_reserve_pk);
                    continue;
                }
            };

            let b_reserve_amt = match balances.get(&b_reserve_pk) {
                Some(amount) => amount,
                None => {
                    log::error!("Failed to get balance for b_reserve_pk: {:?}", b_reserve_pk);
                    continue;
                }
            };

            let supply = match supply_amts.get(&lp_mint_pk) {
                Some(supply_amt) => supply_amt,
                None => {
                    log::error!("Failed to get supply for lp_mint_pk: {:?}", lp_mint_pk);
                    continue;
                }
            };

            let a_per_parent = (*a_reserve_amt as f64) / (*supply as f64);
            let b_per_parent = (*b_reserve_amt as f64) / (*supply as f64);

            let mint_underlying_schema = Dooot::MintUnderlyings(MintUnderlyingDooot {
                mint_pubkey: pool_info.pool_mint.clone(),
                platform_program_pubkey: SAROS_SWAP_PROGRAM.into(),
                mints: vec![
                    pool_info.token_a_mint.clone(),
                    pool_info.token_b_mint.clone(),
                ],
                time: blocktime,
                total_underlying_amounts: vec![(*a_reserve_amt).into(), (*b_reserve_amt).into()],
                mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
            });
            tx.send(mint_underlying_schema).unwrap();
        }
    }

    async fn get_cache(
        &self,
        _config: Option<String>,
        client: deadpool_postgres::Object,
        mut cache: impl CacheLike,
        _dry_run: bool,
    ) -> Result<()> {
        // Should be ran after the state source is ran

        let query = "
            select
                time,
                mint,
                last(total_supply, time)::text as supply
            from indexer.time_mint_supply tms
            join indexer.lookup_liq_pool llp on llp.lp_mint_id = tms.mint_id
            join indexer.lookup_mint lm on lm.mint_id = llp.lp_mint_id
            join indexer.lookup_program lp on lp.program_id = llp.program_id
            where lp.program_pubkey = $1
            group by time, mint;
        ";

        let result = client.query(query, &[&SAROS_SWAP_PROGRAM]).await?;

        let rows_iter = result.into_iter().map(|row| {
            let time = row.get::<_, DateTime<Utc>>("time");
            let mint: String = row.get("mint");
            let supply: String = row.get("supply");
            let supply_parsed = u64::from_str(&supply).unwrap();
            let time_i64 = time.timestamp();

            (time_i64, mint, supply_parsed)
        });

        for (time, mint, supply) in rows_iter {
            let key = Saros::get_supply_cache_key(&mint);
            // Using `time` so that newer cache entries are not overwritten
            cache.set(&key, supply, time, None).await?
        }

        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::fs;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_swap_test() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let txn_json = fs::read_to_string("tests/saros/txn_saros_4yXrAHKr9GP4VdQbdLxkAAGiqu98hjFkq1anDF3GqEUkRXCDryo9uyWMHKamSz1s57B4GLtEiQz1rgMa1EVMhAa9.json").unwrap();

        let decoded_txn = serde_json::from_str::<DecodedTransaction>(&txn_json).unwrap();

        let mut dooot = vec![];
        let parser = Saros;

        parser
            .invoke(
                &decoded_txn,
                &mut dooot,
                cache.clone(),
                rpc,
                &Default::default(),
            )
            .await
            .unwrap();
        assert_eq!(dooot.len(), 2);

        let Dooot::MintUnderlyings(mint_underlying) = &dooot[0] else {
            panic!("Expected a MintUnderlyings schema");
        };
        let Dooot::Swap(swap) = &dooot[1] else {
            panic!("Expected a Swap schema");
        };

        let expected_mint_pubkey = "5kvBykCa3dTU2HVpikGuZ5gsuqrf7L1ywrdMBozh8Hj8";
        let expected_platform_program_pubkey = "SSwapUtytfBdBn1b9NUGG6foMVPtcWgpRU32HToDUZr";
        let expected_mints = vec![
            "So11111111111111111111111111111111111111112".to_string(),
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string(),
        ];
        let expected_mints_qty_per_one_parent = vec![0.004436346933153051, 0.0006157050430035282];
        let expected_total_underlying_amounts =
            vec![Decimal::from(59065421815u64), Decimal::from(8197482890u64)];

        let actual_mint_pubkey = &mint_underlying.mint_pubkey;
        let actual_platform_program_pubkey = &mint_underlying.platform_program_pubkey;
        let actual_mints = &mint_underlying.mints;
        let actual_mints_qty_per_one_parent = &mint_underlying.mints_qty_per_one_parent;
        let actual_total_underlying_amounts = &mint_underlying.total_underlying_amounts;

        assert_eq!(actual_mint_pubkey, expected_mint_pubkey);
        assert_eq!(
            actual_platform_program_pubkey,
            expected_platform_program_pubkey
        );
        assert_eq!(actual_mints, &expected_mints);
        assert_eq!(
            actual_mints_qty_per_one_parent,
            &expected_mints_qty_per_one_parent
        );
        assert_eq!(
            actual_total_underlying_amounts,
            &expected_total_underlying_amounts
        );

        let expected_auth = "eatyCwmyfVuZ7XiDcZxpnRTe5YEvJSefaKwKKd6hatT";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
        let expected_in_amount = Decimal::from(24755476u64);
        let expected_out_amount = Decimal::from(3426855u64);
        let expected_parent_amm_program = Some(
            "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4"
                .parse()
                .unwrap(),
        );
        let expected_market_pubkey = Some(
            "Djxfn7zWFxFqYgwesXfq8BeAirfXwfhQmNcCousXh7G7"
                .parse()
                .unwrap(),
        );

        let actual_auth = &swap.swap_auth_pubkey;
        let actual_in_mint = &swap.in_mint_pubkey;
        let actual_out_mint = &swap.out_mint_pubkey;
        let actual_in_amount = &swap.in_amount;
        let actual_out_amount = &swap.out_amount;
        let actual_parent_amm_program = &swap.parent_amm_program_pubkey;
        let actual_market_pubkey = &swap.market_pubkey;

        assert_eq!(actual_auth, expected_auth);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, &expected_in_amount);
        assert_eq!(actual_out_amount, &expected_out_amount);
        assert_eq!(*actual_parent_amm_program, expected_parent_amm_program);
        assert_eq!(*actual_market_pubkey, expected_market_pubkey);
    }
}
