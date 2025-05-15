use anyhow::{anyhow, Result};
use bytemuck::checked::try_from_bytes;
use fixed::types::U68F60;
use rust_decimal::Decimal;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};

use std::{collections::HashMap, str::FromStr};
use step_ingestooor_idl_gens::kamino_lend_gen::kamino_lend::accounts::{Obligation, Reserve};

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::{
        lending::{LendingGlobalDooot, LendingUserDooot},
        Dooot,
    },
    trait_defs::{
        cache::TimeSeriesCacheLike, discriminatable::Discriminatable, transaction::TransactionLike,
    },
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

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
        dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accounts = txn
            .iter_accounts()
            // .filter(|a| a.owner_program == Some(KAMINO_LEND_PROGRAM))
            .map(|a| {
                // let unpacked_post_data = a
                //     .unpack_post_datum()
                //     .and_then(|pd| pd.ok_or_else(|| anyhow!("No post datum for KL acct!")))?;
                //
                // let unpacked_pre_data = a
                //     .unpack_pre_datum()
                //     .and_then(|pd| pd.ok_or_else(|| anyhow!("No pre datum for KL acct!")))?;
                //
                // Ok((a, unpacked_post_data, unpacked_pre_data))

                // unpack and continue if error
                let unpacked_pre_data = a.unpack_pre_datum().ok().flatten();

                let unpacked_post_data = a.unpack_post_datum().ok().flatten();

                Ok((a, unpacked_pre_data, unpacked_post_data))
            })
            .collect::<Result<Vec<_>>>()?;

        let mut reserve_accts = HashMap::new();
        // Make GState Dooots from this
        let mut changed_reserves = vec![];

        // Make UState Dooots from this
        let mut changed_user_accts = vec![];

        let mut post_borrows = HashMap::new();
        let mut pre_borrows = HashMap::new();
        let mut all_borrows = HashMap::new();

        let mut post_deposits = HashMap::new();
        let mut pre_deposits = HashMap::new();
        let mut all_deposits = HashMap::new();

        for (acc, data_pre, data_post) in accounts.iter() {
            // let disc_pre = &data_pre[0..8];
            // let disc_post = &data_post[0..8];
            // disc should be either data_pre or data_post whichever exists
            // let disc = match (data_pre, data_post) {
            //     (Some(disc_pre), _) if !disc_pre.is_empty() => &disc_pre[0..8],
            //     (_, Some(disc_post)) if !disc_post.is_empty() => &disc_post[0..8],
            //     _ => continue,
            // };

            let disc = data_pre
                .as_ref()
                .and_then(|d| d.get(0..8))
                .or(data_post.as_ref().and_then(|d| d.get(0..8)));

            let key = acc.pubkey;

            match (data_pre, data_post) {
                (Some(data_pre), Some(data_post)) => {
                    if disc == Some(Reserve::discriminator().1) {
                        // Deser all Reserves since we may need them
                        let res: &Reserve = try_from_bytes(&data_post[8..])
                            .map_err(|e| anyhow!("Error deserializing KL Reserve account: {e}"))?;

                        let pk = Pubkey::from_str(key)?;
                        reserve_accts.insert(pk, res);

                        if acc.datum_changed {
                            changed_reserves.push(pk);
                        }
                    } else if disc == Some(Obligation::discriminator().1) && acc.datum_changed {
                        // Only deser user accounts that changed.
                        let ob_post: &Obligation =
                            try_from_bytes(&data_post[8..]).map_err(|e| {
                                anyhow!("Error deserializing KL Obligation account: {e}")
                            })?;

                        let ob_pre: &Obligation = try_from_bytes(&data_pre[8..]).map_err(|e| {
                            anyhow!("Error deserializing KL Obligation account: {e}")
                        })?;

                        changed_user_accts.push(ob_post);

                        ob_pre.deposits.iter().for_each(|d| {
                            pre_deposits.insert(d.deposit_reserve, (d, ob_pre));
                        });

                        ob_post.deposits.iter().for_each(|d| {
                            post_deposits.insert(d.deposit_reserve, (d, ob_post));
                        });

                        ob_pre.borrows.iter().for_each(|b| {
                            pre_borrows.insert(b.borrow_reserve, (b, ob_pre));
                        });

                        ob_post.borrows.iter().for_each(|b| {
                            post_borrows.insert(b.borrow_reserve, (b, ob_post));
                        });
                    }
                }
                (Some(data_pre), None) => {
                    // we have pre but no post - deleted
                    println!("YO");

                    let obligation: &Obligation = try_from_bytes(&data_pre[8..])
                        .map_err(|e| anyhow!("Error deserializing KL Obligation account: {e}"))?;

                    // let Some(reserve) = reserve_accts.get(&borrow.borrow_reserve) else {
                    //     // Not in `accounts` for this txn
                    //     continue;
                    // };

                    let deposit_dooot = Dooot::LendingUser(LendingUserDooot {
                        borrows: Decimal::ZERO,
                        deposits: Decimal::ZERO,
                        mint,
                        platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                        user_pubkey: obligation.owner.to_string(),
                        time: txn.get_block_time(),
                        pool_pubkey: reserve.lending_market.to_string(),
                        borrow_shares: None,
                        deposit_shares: None,
                    });
                }
                _ => {}
            };
        }
        pre_borrows.iter().for_each(|(k, v)| {
            all_borrows.insert(*k, v);
        });
        post_borrows.iter().for_each(|(k, v)| {
            all_borrows.insert(*k, v);
        });

        pre_deposits.iter().for_each(|(k, v)| {
            all_deposits.insert(*k, v);
        });
        post_deposits.iter().for_each(|(k, v)| {
            all_deposits.insert(*k, v);
        });

        println!("Changed user accounts: {:?}", changed_user_accts);

        println!("Pre deposits: {:#?}", pre_deposits);
        println!("Post deposits: {:#?}", post_deposits);

        // Go through user accounts and create dooots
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

                let deposit_dooot = Dooot::LendingUser(LendingUserDooot {
                    borrows: Decimal::ZERO,
                    deposits: token_amount,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_block_time(),
                    pool_pubkey: market.clone(),
                    borrow_shares: None,
                    deposit_shares: None,
                });

                dooots.push(deposit_dooot);
            }

            // User borrows
            for borrow in user_acc.borrows {
                let Some(reserve) = reserve_accts.get(&borrow.borrow_reserve) else {
                    // Not in `accounts` for this txn
                    continue;
                };
                let amt = Self::sf_to_fixed(borrow.borrowed_amount_sf);
                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = amt.to_num::<u64>().into();
                println!("token amount: {} {:?}", token_amount, borrow.borrow_reserve);
                let borrow_dooot = Dooot::LendingUser(LendingUserDooot {
                    borrows: token_amount,
                    deposits: Decimal::ZERO,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_block_time(),
                    pool_pubkey: market.clone(),
                    borrow_shares: None,
                    deposit_shares: None,
                });

                dooots.push(borrow_dooot);
            }
        }

        // loop through all borrows that doesn't exist in post borrows (meaning they were closed)
        for id in all_borrows.keys() {
            match (pre_borrows.get(id), post_borrows.get(id)) {
                (Some(pre), None) => {
                    let borrow = pre.0;
                    let owner = pre.1.owner.to_string();
                    let Some(reserve) = reserve_accts.get(&borrow.borrow_reserve) else {
                        // Not in `accounts` for this txn
                        continue;
                    };
                    let mint = reserve.liquidity.mint_pubkey.to_string();

                    let borrow_dooot = Dooot::LendingUser(LendingUserDooot {
                        borrows: Decimal::ZERO,
                        deposits: Decimal::ZERO,
                        mint,
                        platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                        user_pubkey: owner,
                        time: txn.get_block_time(),
                        pool_pubkey: reserve.lending_market.to_string(),
                        borrow_shares: None,
                        deposit_shares: None,
                    });

                    dooots.push(borrow_dooot);
                }
                (_, _) => {}
            }
        }

        // loop through all deposits that doesn't exist in post deposits (meaning they were closed)
        for id in all_deposits.keys() {
            match (pre_deposits.get(id), post_deposits.get(id)) {
                (Some(pre), None) => {
                    let deposit = pre.0;
                    let owner = pre.1.owner.to_string();
                    let Some(reserve) = reserve_accts.get(&deposit.deposit_reserve) else {
                        // Not in `accounts` for this txn
                        continue;
                    };
                    let mint = reserve.liquidity.mint_pubkey.to_string();

                    let deposit_dooot = Dooot::LendingUser(LendingUserDooot {
                        borrows: Decimal::ZERO,
                        deposits: Decimal::ZERO,
                        mint,
                        platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                        user_pubkey: owner,
                        time: txn.get_block_time(),
                        pool_pubkey: reserve.lending_market.to_string(),
                        borrow_shares: None,
                        deposit_shares: None,
                    });

                    println!("ZERO DOOOT FOR DEPOSIT: {:#?}", deposit_dooot);

                    dooots.push(deposit_dooot);
                }
                (_, _) => {}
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

            let g_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                borrow_apr,
                supply_apr,
                mint,
                platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                total_deposits,
                total_borrows,
                time: txn.get_block_time(),
                pool_pubkey: market,
                borrow_value_ratio: None,
                supply_value_ratio: None,
            });

            dooots.push(g_dooot);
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
        tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let blocktime = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;

        // Hold on to datums for bytemuck refs
        let mut reserve_datums = HashMap::new();
        let mut obligation_datums = HashMap::new();

        let mut reserves_de = HashMap::new();
        // let mut obligations_de = HashMap::new();

        let kamino_pubkey = Pubkey::from_str(KAMINO_LEND_PROGRAM)?;
        let acct_iter = acct_provider.program_accounts(kamino_pubkey, None);

        for acct in acct_iter {
            let data = acct.account.data();
            let Some(discrim) = data.get(..8) else {
                continue;
            };

            if discrim == Reserve::discriminator().1 {
                let data_copy = data[8..].to_vec();
                reserve_datums.insert(acct.pubkey, data_copy);
                log::debug!("Found reserve acct");
            } else if discrim == Obligation::discriminator().1 {
                let data_copy = data[8..].to_vec();
                obligation_datums.insert(acct.pubkey, data_copy);
                log::debug!("Found obligation acct");
            }
        }

        // Deser all reserves, make global dooots in the meantime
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

            let g_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                borrow_apr,
                supply_apr,
                mint,
                platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                total_deposits,
                total_borrows,
                time: blocktime,
                pool_pubkey: market,
                borrow_value_ratio: None,
                supply_value_ratio: None,
            });

            tx.send(g_dooot)?;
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

                let deposit_dooot = Dooot::LendingUser(LendingUserDooot {
                    borrows: Decimal::ZERO,
                    deposits: token_amount,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: blocktime,
                    pool_pubkey: market.clone(),
                    borrow_shares: None,
                    deposit_shares: None,
                });

                tx.send(deposit_dooot)?;
            }

            // User borrows
            for borrow in obligation.borrows.iter() {
                let amt = Self::sf_to_fixed(borrow.borrowed_amount_sf);
                let Some(reserve) = reserves_de.get(&borrow.borrow_reserve) else {
                    log::warn!("Reserve not found for obligation {pubkey}");
                    continue;
                };

                let mint = reserve.liquidity.mint_pubkey.to_string();
                let token_amount = amt.to_num::<u64>().into();

                let borrow_dooot = Dooot::LendingUser(LendingUserDooot {
                    borrows: token_amount,
                    deposits: Decimal::ZERO,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: blocktime,
                    pool_pubkey: market.clone(),
                    borrow_shares: None,
                    deposit_shares: None,
                });

                tx.send(borrow_dooot)?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{KaminoLend, TransactionParserTrait};
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    #[tokio::test]
    async fn test_kamino_withdraw() {
        let file =
            fs::read_to_string("./tests/kamino/withdraw_all.json").expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let kamino = KaminoLend;
        let mut dooots = vec![];
        let (step_utils, cache) = init_test_extras_bare().await;

        kamino
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        println!("{:?}", dooots);
    }

    #[tokio::test]
    async fn test_kamino_withdraw_all_deposits() {
        let file = fs::read_to_string("./tests/kamino/withdraw_all_deposits.json")
            .expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let kamino = KaminoLend;
        let mut dooots = vec![];
        let (step_utils, cache) = init_test_extras_bare().await;

        kamino
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        println!("{:?}", dooots);
    }
}
