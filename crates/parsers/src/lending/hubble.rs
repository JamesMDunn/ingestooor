use crate::state_source::StateSource;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use bytemuck::checked::try_from_bytes;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use std::str::FromStr;
use step_ingestooor_idl_gens::hubble_lending_gen::hubble_lending::accounts::{
    BorrowingMarketState, BorrowingVaultsNew, GlobalConfig, UserMetadata,
};
use step_ingestooor_idl_gens::hubble_lending_gen::hubble_lending::types::UserCollateralAmounts;
use step_ingestooor_sdk::{
    dooot::{
        lending::{LendingGlobalDooot, LendingUserDooot},
        Dooot,
    },
    trait_defs::{
        cache::TimeSeriesCacheLike,
        discriminatable::Discriminatable,
        transaction::{AccountDatumIterItem, TransactionLike},
    },
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

pub struct HubbleLend;

pub const HUBBLE_LEND_PROGRAM: &str = "HubbLeXBb7qyLHt3x7gvYaRrxQmmgExb7fCJgDqFuB6T";

#[async_trait]
impl TransactionParserTrait for HubbleLend {
    fn get_name(&self) -> &'static str {
        "HubbleLend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            HUBBLE_LEND_PROGRAM.into(),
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
        let accounts = get_accounts_data(txn)?;
        // println!("accounts: {:#?}", accounts);

        let mut user_metadata: HashMap<&str, UserMetadata> = HashMap::new();
        let mut global_config: Option<GlobalConfig> = None;
        let mut borrowing_vaults: HashMap<&str, BorrowingVaultsNew> = HashMap::new();
        let mut borrowing_market: HashMap<&str, BorrowingMarketState> = HashMap::new();
        let mut collateral_mints: [Pubkey; 500] = [Pubkey::default(); 500];

        // Loop through accounts and save deserialized data
        for (acc, data_pre, data_post) in accounts.iter() {
            let key = acc.pubkey;
            let Some(disc) = get_discriminator_from_pre_or_post(data_pre, data_post)? else {
                continue;
            };

            // TODO - remove this, otherwise we're skipping accounts that got deleted
            let Some(data_post) = data_post else {
                println!("skipping deleted account: {:#?} {:#?}", key, disc);
                continue;
            };

            if disc == GlobalConfig::discriminator().1 {
                let data_copy = data_post[8..].to_vec();
                let global_config_data = GlobalConfig::deserialize(&mut &data_copy[..])
                    .context("Failed to deserialize global config")?;

                global_config = Some(global_config_data);
            } else if disc == BorrowingVaultsNew::discriminator().1 {
                let data_copy = data_post[8..].to_vec();
                let borrowing_vaults_data = BorrowingVaultsNew::deserialize(&mut &data_copy[..])
                    .context("Failed to deserialize borrowing vaults")?;

                borrowing_vaults.insert(key, borrowing_vaults_data);
            } else if disc == UserMetadata::discriminator().1 {
                let data_copy = data_post[8..].to_vec();
                let user_meta = UserMetadata::deserialize(&mut &data_copy[..])
                    .context("Failed to deserialize market")?;

                user_metadata.insert(key, user_meta);
            } else if disc == BorrowingMarketState::discriminator().1 {
                let data_copy = data_post[8..].to_vec();
                let market_data = BorrowingMarketState::deserialize(&mut &data_copy[..])
                    .context("Failed to deserialize market")?;

                borrowing_market.insert(key, market_data);
            }
        }

        // println!("global config: {:#?}", global_config);
        // println!("borrowing vaults: {:#?}", borrowing_vaults);
        // println!("user metadata: {:#?}", user_metadata);
        // println!("borrowing market: {:#?}", borrowing_market);

        // loop borrowing market state and create global dooots
        for (borrowing_market_key, borrowing_market_data) in borrowing_market.iter() {
            let borrow_value_ratio = borrowing_market_data.stablecoin_borrowed as f64
                / borrowing_market_data.total_stake as f64;

            let borrowing_vault = match borrowing_vaults
                .get(borrowing_market_data.borrowing_vaults.to_string().as_str())
            {
                Some(borrowing_vaults) => borrowing_vaults,
                None => continue,
            };

            println!(
                "borrow_value_ratio: {:#?} {:#?}",
                borrowing_market_key, borrow_value_ratio
            );

            let mut amount_map: HashMap<Pubkey, u64> = HashMap::new();

            for (i, amount) in borrowing_market_data
                .deposited_collateral
                .amounts
                .iter()
                .enumerate()
            {
                let mint = borrowing_vault.collateral_mints[i];

                amount_map.insert(mint, *amount);
            }

            // inactive collateral
            for (i, amount) in borrowing_market_data
                .inactive_collateral
                .amounts
                .iter()
                .enumerate()
            {
                let mint = borrowing_vault.collateral_mints[i];
                let old_amount = amount_map.get(&mint).unwrap_or(&0);
                amount_map.insert(mint, old_amount + amount);
            }

            // global dooot for stablecoin borrows
            let global_lending_state = Dooot::LendingGlobal(LendingGlobalDooot {
                mint: borrowing_market_data.stablecoin_mint.to_string(),
                platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                time,
                total_borrows: Decimal::from(borrowing_market_data.stablecoin_borrowed),
                total_deposits: Decimal::ZERO,
                borrow_apr: 0.0,
                supply_apr: 0.0,
                supply_value_ratio: None,
                borrow_value_ratio: Some(borrow_value_ratio.try_into()?),
                pool_pubkey: borrowing_market_key.to_string(),
            });
            dooots.push(global_lending_state);

            // global dooots for collateral deposits
            for (mint, amount) in amount_map.iter() {
                if amount > &0 {
                    let g_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: mint.to_string(),
                        platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                        total_deposits: Decimal::from(*amount),
                        total_borrows: Decimal::ZERO,
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: None,
                        borrow_value_ratio: None,
                        pool_pubkey: borrowing_market_key.to_string(),
                    });

                    dooots.push(g_dooot);
                }
            }
        }

        for (user_metadata_key, user_metadata_data) in user_metadata.iter() {
            let borrowing_market = match borrowing_market.get(
                user_metadata_data
                    .borrowing_market_state
                    .to_string()
                    .as_str(),
            ) {
                Some(borrowing_market) => borrowing_market,
                None => continue,
            };

            let borrowing_vault = match borrowing_vaults
                .get(borrowing_market.borrowing_vaults.to_string().as_str())
            {
                Some(borrowing_vault) => borrowing_vault,
                None => continue,
            };

            /*
            userStake - 80848
            totalStake - 185445341713

            user/total = 0.000000435966734

            user borrowed - 100500
            total stablecoin borrowed - 230521780964


            100,499.8279627385



            stablecoinBorrowed - 230522013040
            totalStake - 185445341713

            ratio = 1.2430725459

            ratio * userStake = 100,499.9291909232
                         */

            /**
                        example dooot
                        let user_lending_state = Dooot::LendingUser(LendingUserDooot {
                                            borrows,
                                            deposits,
                                            time,
                                            platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                                            mint: bank.mint.to_string(),
                                            user_pubkey: post_user.authority.to_string(),
                                            borrow_shares,
                                            deposit_shares,
                                            pool_pubkey: bank.group.to_string(),
                                        });
            */
            let user_share =
                user_metadata_data.user_stake as f64 / borrowing_market.total_stake as f64;

            let borrowed_stablecoin = user_metadata_data.borrowed_stablecoin as f64;

            // borrow dooot
            let user_lending_state = Dooot::LendingUser(LendingUserDooot {
                time,
                platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                mint: borrowing_market.stablecoin_mint.to_string(),
                user_pubkey: user_metadata_key.to_string(),
                borrows: borrowed_stablecoin.try_into()?,
                deposits: Decimal::ZERO,
                borrow_shares: Some(user_share.try_into()?),
                deposit_shares: Some(Decimal::ZERO),
                pool_pubkey: user_metadata_data.borrowing_market_state.to_string(),
            });

            dooots.push(user_lending_state);

            let amount_map = collateral_to_amount_map(
                user_metadata_data.inactive_collateral,
                user_metadata_data.deposited_collateral,
                borrowing_vault.collateral_mints,
            )?;

            for (mint, amount) in amount_map.iter() {
                if amount > &0 {
                    let user_lending_state = Dooot::LendingUser(LendingUserDooot {
                        time,
                        platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                        mint: mint.to_string(),
                        user_pubkey: user_metadata_key.to_string(),
                        borrows: Decimal::ZERO,
                        deposits: Decimal::from(*amount),
                        borrow_shares: None,
                        deposit_shares: None,
                        pool_pubkey: user_metadata_data.borrowing_market_state.to_string(),
                    });

                    dooots.push(user_lending_state);
                }
            }
        }

        Ok(())
    }
}

impl StateSource for HubbleLend {
    fn get_name(&self) -> &'static str {
        "HubbleLend"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        _tx: std::sync::mpsc::SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let blocktime = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let hubble_pubkey = Pubkey::from_str(HUBBLE_LEND_PROGRAM)?;
        let acct_iter = acct_provider.program_accounts(hubble_pubkey, None);

        let mut global_config_datum: Vec<u8> = vec![];
        let mut borrowing_vaults_datums = HashMap::new();
        let mut user_metadata_datums = HashMap::new();
        let mut borrowing_market_datums = HashMap::new();
        let mut collateral_mints: [Pubkey; 500] = [Pubkey::default(); 500];

        for acct in acct_iter {
            print!(".");
            let data = acct.account.data();
            let Some(discrim) = data.get(..8) else {
                continue;
            };

            if discrim == GlobalConfig::discriminator().1 {
                let data_copy = data[8..].to_vec();
                global_config_datum = data_copy;
            } else if discrim == UserMetadata::discriminator().1 {
                let data_copy = data[8..].to_vec();
                user_metadata_datums.insert(acct.pubkey, data_copy);
            } else if discrim == BorrowingVaultsNew::discriminator().1 {
                let data_copy = data[8..].to_vec();
                borrowing_vaults_datums.insert(acct.pubkey, data_copy);
            } else if discrim == BorrowingMarketState::discriminator().1 {
                let data_copy = data[8..].to_vec();
                borrowing_market_datums.insert(acct.pubkey, data_copy);
            }
        }

        for (borrowing_market_pubkey, datum) in borrowing_market_datums.iter() {
            let market_data = BorrowingMarketState::deserialize(&mut &datum[..])
                .context("Failed to deserialize market")?;

            // let deposits = HashMap::new();
            let borrowing_vault = borrowing_vaults_datums
                .get(&market_data.borrowing_vaults)
                .context("Should not happen")?;
            let borrowing_vault_data = BorrowingVaultsNew::deserialize(&mut &borrowing_vault[..])
                .context("Failed to deserialize vault")?;

            collateral_mints = borrowing_vault_data.collateral_mints;
            // println!("collateral_mints: {:#?}", collateral_mints);

            let mut amount_map = HashMap::new();
            // loop through deposit_amounts
            for (i, amount) in market_data.deposited_collateral.amounts.iter().enumerate() {
                let mint = borrowing_vault_data.collateral_mints[i];

                amount_map.insert(mint, *amount);
            }

            // loop through inactive_collateral and add to amount_map
            for (i, amount) in market_data.inactive_collateral.amounts.iter().enumerate() {
                let mint = borrowing_vault_data.collateral_mints[i];
                let old_amount = amount_map.get(&mint).unwrap_or(&0);
                amount_map.insert(mint, old_amount + amount);
            }

            // Global dooot for stablecoin borrows
            let borrow_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                time: blocktime,
                mint: market_data.stablecoin_mint.to_string(),
                platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                total_deposits: Decimal::ZERO,
                total_borrows: Decimal::from(market_data.stablecoin_borrowed),
                supply_apr: 0.0,
                borrow_apr: 0.0,
                supply_value_ratio: None,
                borrow_value_ratio: None,
                pool_pubkey: borrowing_market_pubkey.to_string(),
            });
            // println!("borrow_dooot: {:#?}", borrow_dooot);
            // tx.send(borrow_dooot)?;

            // loop through amount_map and create global dooots for deposits
            for (mint, amount) in amount_map.iter() {
                if amount > &0 {
                    // println!("mint: {:#?}, amount: {:#?}", mint, amount);

                    let g_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time: blocktime,
                        mint: mint.to_string(),
                        platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                        total_deposits: Decimal::from(*amount),
                        total_borrows: Decimal::ZERO,
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: None,
                        borrow_value_ratio: None,
                        pool_pubkey: borrowing_market_pubkey.to_string(),
                    });

                    // println!("deposit dooot: {:#?}", g_dooot);
                    // tx.send(g_dooot)?;
                }
            }
        }

        if global_config_datum.is_empty() {
            panic!("global_config_datum is empty, this should not happen");
        }

        // loop through user_metadata_datums and create dooots
        for (_user_metadata_pubkey, datum) in user_metadata_datums.iter() {
            let user_metadata = UserMetadata::deserialize(&mut &datum[..])
                .context("Failed to deserialize user_metadata")?;

            // Skip this iteration if the borrowing market state doesn't exist
            let borrowing_market =
                match borrowing_market_datums.get(&user_metadata.borrowing_market_state) {
                    Some(market) => market,
                    None => continue,
                };

            let borrowing_market_data =
                BorrowingMarketState::deserialize(&mut &borrowing_market[..])
                    .context("Failed to deserialize market")?;

            let inactive_collateral = user_metadata.inactive_collateral;
            let deposited_collateral = user_metadata.deposited_collateral;

            let amount_map = collateral_to_amount_map(
                inactive_collateral,
                deposited_collateral,
                collateral_mints,
            )?;

            if user_metadata.borrowed_stablecoin > 0 {
                let u_dooot = Dooot::LendingUser(LendingUserDooot {
                    time: blocktime,
                    mint: borrowing_market_data.stablecoin_mint.to_string(),
                    platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                    user_pubkey: user_metadata.owner.to_string(),
                    borrows: Decimal::from(user_metadata.borrowed_stablecoin),
                    deposits: Decimal::ZERO,
                    pool_pubkey: user_metadata.borrowing_market_state.to_string(),
                    borrow_shares: None,
                    deposit_shares: None,
                });
                println!("borrow u_dooot: {:#?}", u_dooot);
                // tx.send(u_dooot)?;
            }

            // loop through amount_map and create User dooots
            for (mint, amount) in amount_map.iter() {
                if amount > &0 {
                    // println!("mint: {:#?}, amount: {:#?}", mint, amount);

                    let u_dooot = Dooot::LendingUser(LendingUserDooot {
                        time: blocktime,
                        mint: mint.to_string(),
                        platform_program_pubkey: HUBBLE_LEND_PROGRAM.into(),
                        user_pubkey: user_metadata.owner.to_string(),
                        borrows: Decimal::ZERO,
                        deposits: Decimal::from(*amount),
                        pool_pubkey: user_metadata.borrowing_market_state.to_string(),
                        borrow_shares: None,
                        deposit_shares: None,
                    });

                    println!("u_dooot: {:#?}", u_dooot);
                    // tx.send(u_dooot)?;
                }
            }
        }

        Ok(())
    }
}

// function that gets accounts
#[allow(clippy::type_complexity)]
fn get_accounts_data(
    txn: &impl TransactionLike,
) -> Result<Vec<(AccountDatumIterItem, Option<Vec<u8>>, Option<Vec<u8>>)>> {
    let accounts = txn
        .iter_accounts()
        .map(|a| {
            let unpacked_pre_data = a.unpack_pre_datum().ok().flatten();
            let unpacked_post_data = a.unpack_post_datum().ok().flatten();
            Ok((a, unpacked_pre_data, unpacked_post_data))
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(accounts)
}

fn get_discriminator_from_pre_or_post<'a>(
    data_pre: &'a Option<Vec<u8>>,
    data_post: &'a Option<Vec<u8>>,
) -> Result<Option<&'a [u8]>> {
    let disc = data_pre
        .as_ref()
        .and_then(|d| d.get(0..8))
        .or(data_post.as_ref().and_then(|d| d.get(0..8)));

    Ok(disc)
}

fn collateral_to_amount_map(
    inactive_collateral: UserCollateralAmounts,
    deposited_collateral: UserCollateralAmounts,
    collateral_mints: [Pubkey; 500],
) -> Result<HashMap<Pubkey, u64>> {
    let sol_mint = Pubkey::from_str("So11111111111111111111111111111111111111112")?;
    let eth_mint = Pubkey::from_str("7vfCXTUXx5WJV5JADk17DUJ4ksgau7utNKj4b963voxs")?;
    let btc_mint = Pubkey::from_str("9n4nbM75f5Ui33ZbPYXn59EwSgE8CGsHtAeTH5YFeJ9E")?;
    let srm_mint = Pubkey::from_str("SRMuApVNdxXokk5GT7XD5cUUgXMBCoAz2LHeuAoKWRt")?;
    let ray_mint = Pubkey::from_str("4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R")?;
    let ftt_mint = Pubkey::from_str("AGFEad2et2ZJif9jaGpdMixQqvW5i81aBdvKe7PHNfz3")?;
    let msol_mint = Pubkey::from_str("mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So")?;

    let mut amount_map: HashMap<Pubkey, u64> = HashMap::new();

    amount_map.insert(sol_mint, inactive_collateral.sol + deposited_collateral.sol);
    amount_map.insert(eth_mint, inactive_collateral.eth + deposited_collateral.eth);
    amount_map.insert(btc_mint, inactive_collateral.btc + deposited_collateral.btc);
    amount_map.insert(srm_mint, inactive_collateral.srm + deposited_collateral.srm);
    amount_map.insert(ray_mint, inactive_collateral.ray + deposited_collateral.ray);
    amount_map.insert(ftt_mint, inactive_collateral.ftt + deposited_collateral.ftt);
    amount_map.insert(
        msol_mint,
        inactive_collateral.msol + deposited_collateral.msol,
    );

    // loop through inactive_collateral and match mint using token_id
    for collateral in inactive_collateral.extra_collaterals.iter() {
        let mint = collateral_mints[collateral.token_id as usize];
        amount_map.insert(mint, collateral.amount);
    }

    // loop through deposited_collateral and match mint using token_id
    for collateral in deposited_collateral.extra_collaterals.iter() {
        let mint = collateral_mints[collateral.token_id as usize];
        let old_amount = amount_map.get(&mint).copied().unwrap_or(0);
        amount_map.insert(mint, old_amount + collateral.amount);
    }

    Ok(amount_map)
}

#[cfg(test)]
mod tests {
    use crate::lending::hubble::HubbleLend;
    use crate::TransactionParserTrait;
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::dooot::Dooot;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    async fn setup_hubble_test(json_file_name: &str) -> Vec<Dooot> {
        let file_path = format!("./tests/hubble/{}", json_file_name);
        let file = fs::read_to_string(file_path).expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let hubble = HubbleLend;
        let mut dooots = vec![];
        let (step_utils, cache) = init_test_extras_bare().await;

        hubble
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        dooots
    }

    #[tokio::test]
    async fn test_hubble_deposit() {
        let dooots = setup_hubble_test("deposit.json").await;

        println!("Dooots: {:#?}", dooots);
    }
}
