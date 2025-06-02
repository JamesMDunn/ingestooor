use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use std::io::Write;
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
        _dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let accounts = get_accounts_data(txn)?;
        println!("accounts: {:#?}", accounts);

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
        amount_map.insert(mint, collateral.amount);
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
