use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
    sync::Arc,
};

use crate::{state_source::StateSource, TransactionParserFilter};
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::atrix_v1_gen::{InstructionUnion, PoolAccount};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        LPInfoGStateSchema, LPInfoUnderlyingMintVault, LiquidityChangeEventSchema,
        MintUnderlyingSchema, Schema,
    },
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        step_utils::StepUtils,
        util_fns::{convert_blocktime_to_micros, get_partially_decoded_variant},
    },
};
use tokio::sync::Mutex;

pub struct AtrixAmmV1;

const ATRIX_AMM_V1_PROGRAM: &str = "HvwYjjzPbXWpykgVZhqvvfeeaSraQVnTiQibofaFw9M7";
const POOL_DISCRIMATOR: &[u8] = &[0x74, 0xd2, 0xbb, 0x77, 0xc4, 0xc4, 0x34, 0x89];

#[async_trait]
impl crate::TransactionParserTrait for AtrixAmmV1 {
    fn get_name(&self) -> &'static str {
        "AtrixAMMV1"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            ATRIX_AMM_V1_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = decoded_transaction.get_block_time();
        let accts: Vec<_> = decoded_transaction
            .iter_accounts()
            .filter(|a| a.owner_program.is_some_and(|p| p == ATRIX_AMM_V1_PROGRAM))
            .collect();

        for acct in accts {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!("Failed to unpack post datum for Atrix AMM V1. Closed account?");
                continue;
            };
            if post[..8] != *POOL_DISCRIMATOR {
                continue;
            }
            let post_pool_acc = PoolAccount::deserialize(&mut &post[8..])?;
            let was_created = acct.pre_datum.is_none();
            if was_created {
                let curve_type = if post_pool_acc.pool_type == 0 {
                    step_ingestooor_sdk::schema::CurveType::ConstantProduct
                } else {
                    step_ingestooor_sdk::schema::CurveType::Stable
                };
                let lp_info = Schema::LPInfoGState(LPInfoGStateSchema {
                    curve_type,
                    lp_mint: Some(post_pool_acc.lp_mint.to_string()),
                    pool: acct.pubkey.into(),
                    program: ATRIX_AMM_V1_PROGRAM.into(),
                    underlyings: vec![
                        LPInfoUnderlyingMintVault {
                            mint: post_pool_acc.coin_mint.to_string(),
                            vault: post_pool_acc.pool_coin_account.to_string(),
                        },
                        LPInfoUnderlyingMintVault {
                            mint: post_pool_acc.pc_mint.to_string(),
                            vault: post_pool_acc.pool_pc_account.to_string(),
                        },
                    ],
                });
                schema.push(lp_info);
            }
            let pool_mint = post_pool_acc.lp_mint.to_string();
            let token_a = post_pool_acc.coin_mint.to_string();
            let token_b = post_pool_acc.pc_mint.to_string();
            let lp_mint_data =
                Self::get_lp_mint_supply(decoded_transaction, cache.clone(), &pool_mint).await;

            if !was_created && acct.pre_datum != acct.post_datum {
                let Some(pre_datum) = acct.unpack_pre_datum()? else {
                    log::warn!("Failed to unpack pre datum for Atrix AMM V1.");
                    continue;
                };
                let pre_pool_acc = PoolAccount::deserialize(&mut &pre_datum[8..])?;
                let a_diff = post_pool_acc.pca - pre_pool_acc.pca;
                let b_diff = post_pool_acc.ppca - pre_pool_acc.ppca;

                // need to check instructions to get owner
                let mut owner = None;
                for ix in decoded_transaction.get_flattened_ixs() {
                    let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                        continue;
                    };
                    if part_dec.program_id != ATRIX_AMM_V1_PROGRAM {
                        continue;
                    }
                    let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
                    let ix_decoded = match InstructionUnion::try_from_slice(&ix_bytes) {
                        Ok(union) => union,
                        Err(_) => {
                            log::warn!(
                                "Unknown ix variant for atrix. Bytes: {:?} Sig: {}",
                                &ix_bytes[..8],
                                decoded_transaction.get_signature(),
                            );
                            continue;
                        }
                    };
                    owner = match ix_decoded {
                        InstructionUnion::Ix1(_)
                        | InstructionUnion::AdminSyncBalancesAndStart(_)
                        | InstructionUnion::AdminCancel(_)
                        | InstructionUnion::AdminSetMm(_) => Some(part_dec.accounts[4].to_string()),
                        InstructionUnion::PlaceIx(_) => Some(part_dec.accounts[5].to_string()),
                        InstructionUnion::Withdraw(_) => Some(part_dec.accounts[8].to_string()),
                        InstructionUnion::Ix1UpdateMarket(_) => {
                            Some(part_dec.accounts[7].to_string())
                        }
                        _ => {
                            log::warn!("Unknown instruction variant without userAuthority acc");
                            return Err(anyhow!(
                                "Unknown instruction variant without userAuthority acc"
                            ));
                        }
                    };
                }
                let liq_change = Schema::LiquidityChangeEvent(LiquidityChangeEventSchema {
                    time,
                    owner: owner
                        .ok_or_else(|| anyhow!("Unreachable - Atrix owner not found"))?
                        .to_string(),
                    pool: acct.pubkey.to_string(),
                    mints: vec![token_a.clone(), token_b.clone()],
                    amounts: vec![
                        Decimal::from(a_diff) * Decimal::NEGATIVE_ONE,
                        Decimal::from(b_diff) * Decimal::NEGATIVE_ONE,
                    ],
                });
                schema.push(liq_change);
            }

            if let Some(supply) = lp_mint_data {
                let post_token_a_balance = decoded_transaction
                    .get_post_token_account_balance(&token_a)?
                    .ok_or_else(|| anyhow!("Atrix - Token A balance not found"))?;
                let post_token_b_balance = decoded_transaction
                    .get_post_token_account_balance(&token_b)?
                    .ok_or_else(|| anyhow!("Atrix - Token B balance not found"))?;

                let a_per_parent = (post_token_a_balance as f64) / (supply as f64);
                let b_per_parent = (post_token_b_balance as f64) / (supply as f64);

                let mint_underlying_schema = Schema::MintUnderlyings(MintUnderlyingSchema {
                    mint_pubkey: pool_mint,
                    platform_program_pubkey: ATRIX_AMM_V1_PROGRAM.into(),
                    mints: vec![token_a, token_b],
                    time,
                    total_underlying_amounts: vec![
                        post_token_a_balance.into(),
                        post_token_b_balance.into(),
                    ],
                    mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
                });

                schema.push(mint_underlying_schema);
            }
        }
        Ok(())
    }
}

impl AtrixAmmV1 {
    /// Get supply of LP mint, but it might not be in this txn. If not, grab from cache.
    pub async fn get_lp_mint_supply<'a>(
        txn: &'a impl TransactionLike,
        cache: Arc<Mutex<impl CacheLike + 'a>>,
        mint: &'a str,
    ) -> Option<u64> {
        let supply_from_accts = txn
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

        let mut cache = cache.lock().await;
        let supply_cache_key = Self::get_supply_cache_key(mint);

        match supply_from_accts {
            Some(supply) => {
                // Cache the supply since we've found it in this txn
                cache
                    .set(
                        &supply_cache_key,
                        supply,
                        txn.get_block_time().and_utc().timestamp(),
                        None,
                    )
                    .await
                    .ok();
                Some(supply)
            }
            None => cache
                .get::<Option<u64>, String>(supply_cache_key)
                .await
                .inspect_err(|e| log::error!("{e}"))
                .ok()
                .and_then(|result| result),
        }
    }

    pub fn get_supply_cache_key(mint: &str) -> String {
        format!("atrix_v1_lp_supply_{}", mint)
    }
}

impl StateSource for AtrixAmmV1 {
    fn get_name(&self) -> &'static str {
        "AtrixAMMV1"
    }
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Schema>,
    ) {
        let blocktime =
            convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None).unwrap();
        let atrix_pk = ATRIX_AMM_V1_PROGRAM.parse::<Pubkey>().unwrap();
        let atrix_accts_iter = acct_provider.program_accounts(atrix_pk, None);

        let mut atrix_accounts_lookup = HashMap::new();
        let mut lp_mints = HashSet::new();
        let mut supply_amts = HashMap::new();

        for acct in atrix_accts_iter {
            let pk = acct.pubkey;
            let data = acct.account.data();
            if data[0..8] != *POOL_DISCRIMATOR {
                continue;
            }
            let pool_acct = PoolAccount::deserialize(&mut &data[8..]).unwrap();
            let pool_mint = pool_acct.lp_mint.to_string();
            let token_a = pool_acct.coin_mint.to_string();
            let token_b = pool_acct.pc_mint.to_string();
            let curve_type = if pool_acct.pool_type == 0 {
                step_ingestooor_sdk::schema::CurveType::ConstantProduct
            } else {
                step_ingestooor_sdk::schema::CurveType::Stable
            };
            let lp_mint_pk = Pubkey::from_str(&pool_mint).unwrap();
            lp_mints.insert(lp_mint_pk);

            let lp_info_schema = Schema::LPInfoGState(LPInfoGStateSchema {
                curve_type,
                lp_mint: Some(pool_mint.clone()),
                pool: pk.to_string(),
                program: ATRIX_AMM_V1_PROGRAM.into(),
                underlyings: vec![
                    LPInfoUnderlyingMintVault {
                        mint: token_a,
                        vault: pool_acct.pool_coin_account.to_string(),
                    },
                    LPInfoUnderlyingMintVault {
                        mint: token_b,
                        vault: pool_acct.pool_pc_account.to_string(),
                    },
                ],
            });
            tx.send(lp_info_schema).unwrap();

            atrix_accounts_lookup.insert(pk, pool_acct);
        }

        // Get all token accounts referenced by Atrix pools
        let all_accounts_iter = acct_provider.all_accounts();
        for acct in all_accounts_iter {
            let pk = acct.pubkey;
            if lp_mints.contains(&pk) {
                let data = acct.account.data();
                let supply = u64::from_le_bytes(data[36..44].try_into().unwrap());
                supply_amts.insert(pk, supply);
            }
        }

        for pool_info in atrix_accounts_lookup.into_values() {
            let lp_mint_pk = pool_info.lp_mint;

            let a_reserve_amt = pool_info.pca;
            let b_reserve_amt = pool_info.ppca;
            let supply = supply_amts.get(&lp_mint_pk).unwrap();

            let a_per_parent = (a_reserve_amt as f64) / (*supply as f64);
            let b_per_parent = (b_reserve_amt as f64) / (*supply as f64);

            let mint_underlying_schema = Schema::MintUnderlyings(MintUnderlyingSchema {
                mint_pubkey: lp_mint_pk.to_string(),
                platform_program_pubkey: ATRIX_AMM_V1_PROGRAM.into(),
                mints: vec![
                    pool_info.coin_mint.to_string(),
                    pool_info.pc_mint.to_string(),
                ],
                time: blocktime,
                total_underlying_amounts: vec![(a_reserve_amt).into(), (b_reserve_amt).into()],
                mints_qty_per_one_parent: vec![a_per_parent, b_per_parent],
            });
            tx.send(mint_underlying_schema).unwrap();
        }
    }
}
