use anyhow::{anyhow, Result};
use bytemuck::checked::try_from_bytes;
use chrono::NaiveDateTime;
use fixed::types::U68F60;
use rust_decimal::Decimal;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};

use std::{collections::HashMap, str::FromStr, sync::Arc};
use step_ingestooor_idl_gens::kamino_lend_gen::{Obligation, Reserve};

use async_trait::async_trait;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        lending::{LendingGStateSchema, LendingUStateSchema},
        Schema,
    },
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};

pub struct KaminoLend;

pub const KAMINO_LEND_PROGRAM: &str = "KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD";

#[async_trait]
impl TransactionParserTrait for KaminoLend {
    fn get_name(&self) -> &'static str {
        "KaminoLend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            KAMINO_LEND_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schemas: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc_client: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accounts = txn
            .iter_accounts()
            .filter(|a| a.owner_program.is_some_and(|v| v == KAMINO_LEND_PROGRAM))
            .map(|a| {
                let unpacked = a
                    .unpack_post_datum()
                    .and_then(|pd| pd.ok_or_else(|| anyhow!("No post datum for KL acct!")))?;

                Ok((a, unpacked))
            })
            .collect::<Result<Vec<_>>>()?;

        let mut reserve_accts = HashMap::new();
        // Make GState Schemas from this
        let mut changed_reserves = vec![];
        // Make UState Schemas from this
        let mut changed_user_accts = vec![];

        for (acc, data) in accounts.iter() {
            let disc = &data[0..8];

            let key = acc.pubkey;

            if disc == Reserve::DISCRIMINATOR {
                // Deser all Reserves since we may need them
                let res: &Reserve = try_from_bytes(&data[8..])
                    .map_err(|e| anyhow!("Error deserializing KL Reserve account: {e}"))?;

                let pk = Pubkey::from_str(key)?;
                reserve_accts.insert(pk, res);

                if acc.datum_changed {
                    changed_reserves.push(pk);
                }
            } else if disc == Obligation::DISCRIMINATOR && acc.datum_changed {
                // Only deser user accounts that changed.
                let ob: &Obligation = try_from_bytes(&data[8..])
                    .map_err(|e| anyhow!("Error deserializing KL Obligation account: {e}"))?;

                changed_user_accts.push(ob);
            }
        }

        // Go through user accounts and create schemas
        for user_acc in changed_user_accts {
            let user_pubkey = user_acc.owner.to_string();
            let market = user_acc.lending_market.to_string();
            // User deposits
            for deposit in user_acc.deposits {
                let Some(reserve) = reserve_accts.get(&deposit.deposit_reserve) else {
                    // Not in `accounts` for this txn
                    continue;
                };
                let amt = U68F60::from(deposit.deposited_amount);
                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let deposit_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: Decimal::ZERO,
                    deposits: token_amount,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_blocktime_as_naive_datetime()?,
                    pool_pubkey: Some(market.clone()),
                });

                schemas.push(deposit_schema);
            }

            // User borrows
            for borrow in user_acc.borrows {
                let Some(reserve) = reserve_accts.get(&borrow.borrow_reserve) else {
                    // Not in `accounts` for this txn
                    continue;
                };
                let amt = Self::sf_to_fixed(borrow.borrowed_amount_sf);
                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let borrow_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: token_amount,
                    deposits: Decimal::ZERO,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_blocktime_as_naive_datetime()?,
                    pool_pubkey: Some(market.clone()),
                });

                schemas.push(borrow_schema);
            }
        }

        // Make global states from changed Reserves
        for res_key in changed_reserves {
            let reserve = reserve_accts
                .get(&res_key)
                .ok_or_else(|| anyhow!("Reserve not found in txn {}", txn.get_signature()))?;

            let mint = reserve.liquidity.mint_pubkey.to_string();
            let market = reserve.lending_market.to_string();

            let (supply_apr, borrow_apr) = reserve.get_rates();
            let total_deposits =
                Decimal::from(reserve.liquidity.total_supply().floor().to_num::<u64>());
            let total_borrows =
                Decimal::from(reserve.liquidity.total_borrows().floor().to_num::<u64>());

            let g_schema = Schema::LendingGState(LendingGStateSchema {
                borrow_apr,
                supply_apr,
                mint,
                platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                total_deposits,
                total_borrows,
                time: txn.get_blocktime_as_naive_datetime()?,
                pool_pubkey: Some(market),
            });

            schemas.push(g_schema);
        }

        Ok(())
    }
}

impl KaminoLend {
    pub fn sf_to_fixed(num: u128) -> U68F60 {
        U68F60::from_bits(num)
    }
}

impl StateSource for KaminoLend {
    fn get_name(&self) -> &'static str {
        "KaminoLend"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Schema>,
    ) {
        let blocktime =
            NaiveDateTime::from_timestamp_opt(acct_provider.get_block_time(), 0).unwrap();

        // Hold on to datums for bytemuck refs
        let mut reserve_datums = HashMap::new();
        let mut obligation_datums = HashMap::new();

        let mut reserves_de = HashMap::new();
        // let mut obligations_de = HashMap::new();

        let kamino_pubkey = Pubkey::from_str(KAMINO_LEND_PROGRAM).unwrap();
        let acct_iter = acct_provider.program_accounts(kamino_pubkey, None);

        for acct in acct_iter {
            let data = acct.account.data();
            let Some(discrim) = data.get(..8) else {
                continue;
            };

            if discrim == Reserve::DISCRIMINATOR {
                let data_copy = data[8..].to_vec();
                reserve_datums.insert(acct.pubkey, data_copy);
                log::debug!("Found reserve acct");
            } else if discrim == Obligation::DISCRIMINATOR {
                let data_copy = data[8..].to_vec();
                obligation_datums.insert(acct.pubkey, data_copy);
                log::debug!("Found obligation acct");
            }
        }

        // Deser all reserves, make global schemas in the meantime
        for (pubkey, datum) in reserve_datums.iter() {
            let Ok(reserve) = try_from_bytes::<Reserve>(datum) else {
                log::warn!("Failed to deserialize reserve: {pubkey}");
                continue;
            };
            reserves_de.insert(*pubkey, reserve);

            let mint = reserve.liquidity.mint_pubkey.to_string();
            let market = reserve.lending_market.to_string();
            let (supply_apr, borrow_apr) = reserve.get_rates();
            let total_deposits =
                Decimal::from(reserve.liquidity.total_supply().floor().to_num::<u64>());
            let total_borrows =
                Decimal::from(reserve.liquidity.total_borrows().floor().to_num::<u64>());

            let g_schema = Schema::LendingGState(LendingGStateSchema {
                borrow_apr,
                supply_apr,
                mint,
                platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                total_deposits,
                total_borrows,
                time: blocktime,
                pool_pubkey: Some(market),
            });

            tx.send(g_schema).unwrap();
        }

        for (pubkey, datum) in obligation_datums.iter() {
            let Ok(obligation) = try_from_bytes::<Obligation>(datum) else {
                log::warn!("Failed to deserialize Obligation: {pubkey}");
                continue;
            };
            let user_pubkey = obligation.owner.to_string();
            let market = obligation.lending_market.to_string();
            // User deposits first
            for deposit in obligation.deposits.iter() {
                let amt = U68F60::from(deposit.deposited_amount);
                let Some(reserve) = reserves_de.get(&deposit.deposit_reserve) else {
                    log::warn!("Reserve not found for obligation {pubkey}");
                    continue;
                };

                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let deposit_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: Decimal::ZERO,
                    deposits: token_amount,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: blocktime,
                    pool_pubkey: Some(market.clone()),
                });

                tx.send(deposit_schema).unwrap();
            }

            // User borrows
            for borrow in obligation.borrows.iter() {
                let amt = Self::sf_to_fixed(borrow.borrowed_amount_sf);
                let Some(reserve) = reserves_de.get(&borrow.borrow_reserve) else {
                    log::warn!("Reserve not found for obligation {pubkey}");
                    continue;
                };

                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let borrow_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: token_amount,
                    deposits: Decimal::ZERO,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: blocktime,
                    pool_pubkey: Some(market.clone()),
                });

                tx.send(borrow_schema).unwrap();
            }
        }
    }
}
