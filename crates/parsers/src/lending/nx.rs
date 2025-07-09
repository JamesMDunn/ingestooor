use crate::staking::marinade::SOL_MINT;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::nx_lending_gen::nx_lending::accounts::{
    fragmetricPosition, lendingAccount, lendingPool, solayerPool,
};
use step_ingestooor_idl_gens::nx_lending_gen::nx_lending::accounts::{
    position, vSolPool, vSolPosition,
};
use step_ingestooor_idl_gens::nx_leverage_gen::nx_leverage::accounts::{
    jupiterAccount, marginAccount, marginPool,
};
use step_ingestooor_sdk::{
    dooot::{lending::LendingGlobalDooot, Dooot, LendingUserDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

const NX_LEVERAGE_PROGRAM: &str = "NXFiKimQN3QSL3CDhCXddyVmLfrai8HK36bHKaAzK7g";
const NX_LENDING_PROGRAM: &str = "EHBN9YKtMmrZhj8JZqyBQRGqyyeHw5xUB1Q5eAHszuMt";
const VSOL_MINT: &str = "vSoLxydx6akxyMD9XEcPvGYNGq6Nn66oqVb3UkGkei7";
const DISC_BYTE: usize = 8;
const MARGIN_ACC_DISC: &[u8] = &[0x85, 0xdc, 0xad, 0xd5, 0xb3, 0xd3, 0x2b, 0xee];
const JUPITER_ACC_DISC: &[u8] = &[0xb6, 0x3b, 0x7d, 0x09, 0x7f, 0xd1, 0xe8, 0x03];
const LENDING_ACC_DISC: &[u8] = &[0xe4, 0x5e, 0x82, 0x51, 0xbb, 0xb6, 0xe6, 0x55];
const MARGIN_POOL_DISC: &[u8] = &[0x8e, 0xff, 0x1c, 0x20, 0xc4, 0xa8, 0xaa, 0xaf];
const LENDING_POOL_DISC: &[u8] = &[0xd0, 0x28, 0xf2, 0x52, 0xba, 0x12, 0x4b, 0x24];
const SOLAYER_POOL_DISC: &[u8] = &[0x65, 0xc0, 0x27, 0xbf, 0x34, 0xa5, 0x46, 0xf6];
const VSOL_POOL_DISC: &[u8] = &[0x4a, 0x4c, 0xfc, 0x0d, 0xcf, 0x80, 0x41, 0xda];
const FRAG_POSITION_ACC_DISC: &[u8] = &[0xd6, 0xf2, 0x8f, 0xea, 0x92, 0x1b, 0x15, 0x01];
const SOLAYER_POSITION_ACC_DISC: &[u8] = &[0xaa, 0xbc, 0x8f, 0xe4, 0x7a, 0x40, 0xf7, 0xd0];
const VSOL_POSITION_ACC_DISC: &[u8] = &[0x73, 0xc8, 0x9c, 0x26, 0xc2, 0xa1, 0xc0, 0x35];

pub struct Nx;

#[async_trait]
impl TransactionParserTrait for Nx {
    fn get_name(&self) -> &'static str {
        "Nx"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(NX_LENDING_PROGRAM.to_string()),
            TransactionParserFilter::ProgramId(NX_LEVERAGE_PROGRAM.to_string()),
        ]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        println!("we got txn");
        let time = txn.get_block_time();
        let accts_iter = txn.iter_accounts().filter(|a| matches!(a.post_owner_program, Some(p) if p == NX_LENDING_PROGRAM || p == NX_LEVERAGE_PROGRAM)
        );

        for acct in accts_iter {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!(
                    "No post datum for MarginFi acct {}, may be closed",
                    acct.pubkey
                );
                continue;
            };
            // println!("post {:?} {}", post.len(), acct.pubkey);

            let disc = &post[..DISC_BYTE];
            match disc {
                //todo: this gotta be leverage dooot
                FRAG_POSITION_ACC_DISC => {
                    let info = fragmetricPosition::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
                        println!("pos: {:?}", pos);
                        let lending_user_dooot = LendingUserDooot {
                            time,
                            mint: pos.collateral_mint.to_string(),
                            platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: Decimal::from(pos.collateral_tokens),
                            borrows: Decimal::from(pos.borrow_tokens),
                            deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                            borrow_shares: Some(Decimal::from(pos.borrow_note)),
                            pool_pubkey: info.nx_market.to_string(),
                            lending_address_pubkey: None,
                        };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                //todo: this gotta be leverage dooot
                SOLAYER_POSITION_ACC_DISC => {
                    let info = position::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
                        println!("{:#?}", pos);
                        let lending_user_dooot = LendingUserDooot {
                            time,
                            mint: pos.collateral_mint.to_string(),
                            platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: Decimal::from(pos.collateral_tokens),
                            borrows: Decimal::from(pos.borrow_tokens),
                            deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                            borrow_shares: Some(Decimal::from(pos.borrow_note)),
                            pool_pubkey: info.nx_market.to_string(),
                            lending_address_pubkey: None,
                        };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                //todo: this gotta be leverage dooot
                VSOL_POSITION_ACC_DISC => {
                    let info = vSolPosition::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
                        println!("{:#?}", pos);
                        let lending_user_dooot = LendingUserDooot {
                            time,
                            mint: pos.collateral_mint.to_string(),
                            platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: Decimal::from(pos.collateral_tokens),
                            borrows: Decimal::from(pos.borrow_tokens),
                            deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                            borrow_shares: Some(Decimal::from(pos.borrow_note)),
                            pool_pubkey: info.nx_market.to_string(),
                            lending_address_pubkey: None,
                        };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                MARGIN_ACC_DISC => {
                    let info = marginAccount::deserialize(&mut &post[DISC_BYTE..])?;
                    println!("{:#?}", info);
                    let deposits = &info.deposits;
                    let borrows = &info.loans;

                    for loan in borrows {
                        for deposit in deposits {
                            let lending_user_dooot = LendingUserDooot {
                                time,
                                mint: deposit.token_mint.to_string(),
                                platform_program_pubkey: acct
                                    .post_owner_program
                                    .expect("cannot parsed the owner pid")
                                    .to_string(),
                                user_pubkey: info.owner.to_string(),
                                deposits: Decimal::from(deposit.deposit_token),
                                borrows: Decimal::from(loan.loan_token),
                                deposit_shares: Some(Decimal::from(deposit.deposit_note)),
                                borrow_shares: Some(Decimal::from(loan.loan_note)),
                                pool_pubkey: info.leveragefi.to_string(),
                                lending_address_pubkey: Some(acct.pubkey.to_string()),
                            };
                            dooot.push(Dooot::LendingUser(lending_user_dooot));
                            if info.active_collateral.to_string()
                                != "11111111111111111111111111111111"
                            {
                                let lending_user_dooot = Dooot::LendingUser(LendingUserDooot {
                                    time,
                                    mint: info.active_collateral.to_string(),
                                    platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                                    user_pubkey: info.owner.to_string(),
                                    deposits: if deposit.token_mint == info.active_collateral {
                                        Decimal::from(deposit.deposit_token)
                                    } else {
                                        Decimal::ZERO
                                    },
                                    borrows: if loan.token_mint == info.active_loan {
                                        Decimal::from(loan.loan_token)
                                    } else {
                                        Decimal::ZERO
                                    },
                                    deposit_shares: Some(Decimal::from(info.jlp_notes)),
                                    borrow_shares: Some(Decimal::from(loan.loan_note)),
                                    pool_pubkey: info.leveragefi.to_string(),
                                    lending_address_pubkey: Some(acct.pubkey.to_string()),
                                });
                                dooot.push(lending_user_dooot);
                            }
                        }
                    }
                }
                MARGIN_POOL_DISC => {
                    let info = marginPool::deserialize(&mut &post[DISC_BYTE..])?;
                    println!("{:#?}", info);
                    let lending_global = LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                        total_deposits: Decimal::from(info.deposit_tokens),
                        total_borrows: Decimal::from(info.borrowed_tokens),
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: Some(Decimal::from(info.deposit_interest)),
                        borrow_value_ratio: Some(Decimal::from(info.loan_interest)),
                        pool_pubkey: acct.pubkey.to_string(),
                    };
                    dooot.push(Dooot::LendingGlobal(lending_global));
                }
                JUPITER_ACC_DISC => {
                    let info = jupiterAccount::deserialize(&mut &post[DISC_BYTE..])?;
                    println!("{:#?}", info);
                    let program = acct
                        .post_owner_program
                        .context("failed to get program owner")?
                        .to_string();

                    //todo: check this again
                    let lending_user_dooot = LendingUserDooot {
                        time,
                        mint: info.jlp_mint.to_string(),
                        platform_program_pubkey: program,
                        user_pubkey: info.admin.to_string(),
                        deposits: Decimal::from(info.jlp_position),
                        borrows: Decimal::ZERO,
                        deposit_shares: Some(Decimal::from(info.jupiter_notes)),
                        borrow_shares: None,
                        pool_pubkey: info.leveragefi.to_string(),
                        lending_address_pubkey: Some(acct.pubkey.to_string()),
                    };
                    dooot.push(Dooot::LendingUser(lending_user_dooot));
                }
                LENDING_POOL_DISC => {
                    let info = lendingPool::deserialize(&mut &post[DISC_BYTE..])?;
                    let supply_value_ratio = Decimal::from(info.deposit_interest);
                    let borrow_value_ratio = Decimal::from(info.borrow_interest);
                    let lending_global_dooot = LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                        total_deposits: Decimal::from(info.deposit_tokens),
                        total_borrows: Decimal::from(info.borrow_tokens),
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: Some(supply_value_ratio),
                        borrow_value_ratio: Some(borrow_value_ratio),
                        pool_pubkey: acct.pubkey.to_string(),
                    };
                    dooot.push(Dooot::LendingGlobal(lending_global_dooot));
                }
                LENDING_ACC_DISC => {
                    let info = lendingAccount::deserialize(&mut &post[DISC_BYTE..])?;
                    println!("lending acc {:#?}", info);
                    let lending_user_dooot = LendingUserDooot {
                        time,
                        mint: SOL_MINT.to_string(),
                        platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                        user_pubkey: info.owner.to_string(),
                        deposits: Decimal::from(info.deposit_tokens),
                        borrows: Decimal::ZERO,
                        deposit_shares: Some(Decimal::from(info.deposit_notes)),
                        borrow_shares: None,
                        pool_pubkey: acct.pubkey.to_string(),
                        lending_address_pubkey: None,
                    };
                    dooot.push(Dooot::LendingUser(lending_user_dooot));
                }
                VSOL_POOL_DISC => {
                    // todo: we can represent this with the lending global dooot but it's more suitable as LeverageGlobalDooot imo
                    let info = vSolPool::deserialize(&mut &post[DISC_BYTE..])?;
                    let lending_global_dooot = LendingGlobalDooot {
                        time,
                        mint: VSOL_MINT.to_string(),
                        platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                        total_deposits: Decimal::from(info.vsol_leverage_tokens),
                        total_borrows: Decimal::ZERO,
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: Some(Decimal::from(
                            info.last_vsol_point_per_leverage_note,
                        )),
                        borrow_value_ratio: None,
                        pool_pubkey: acct.pubkey.to_string(),
                    };
                    dooot.push(Dooot::LendingGlobal(lending_global_dooot));
                }
                SOLAYER_POOL_DISC => {
                    let info = solayerPool::deserialize(&mut &post[DISC_BYTE..])?;
                    let lending_global_dooot = LendingGlobalDooot {
                        time,
                        mint: info.lrt_mint.to_string(),
                        platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                        total_deposits: Decimal::from(info.amount),
                        total_borrows: Decimal::ZERO,
                        supply_apr: 0.0, // solayer pool doesnt have a apr but have a point system
                        borrow_apr: 0.0,
                        supply_value_ratio: None,
                        borrow_value_ratio: None,
                        pool_pubkey: acct.pubkey.to_string(),
                    };
                    dooot.push(Dooot::LendingGlobal(lending_global_dooot));
                }
                _ => continue,
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::test_utils::init_test_extras_bare,
    };

    #[tokio::test]
    async fn test_deposit_sol() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/frag.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot);
        // assert_eq!(dooot.len(), 2);
    }
    #[tokio::test]
    async fn leverage_ssol() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/leverage_ssol.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot);
        // assert_eq!(dooot.len(), 2);
    }
    #[tokio::test]
    async fn lend_deposit_sol() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/lend_deposit_sol.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot);
        // assert_eq!(dooot.len(), 2);
    }
    #[tokio::test]
    async fn test_leverage_add() {
        //todo check this
        let (utils, cache) = init_test_extras_bare().await;
        // let txn_f = fs::read_to_string("tests/nx/bune.json").unwrap();
        let txn_f = fs::read_to_string("tests/nx/leverage_add.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot)
    }
    #[tokio::test]
    async fn test_leverage_withdraw1() {
        //todo check this
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/leverage_withdraw1.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot)
    }
    #[tokio::test]
    async fn test_leverage_withdraw2() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/leverage_withdraw2.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot)
    }
    #[tokio::test]
    async fn test_withdraw_lend() {
        let (utils, cache) = init_test_extras_bare().await;
        // let txn_f = fs::read_to_string("tests/nx/leverage_ssol.json").unwrap();
        let txn_f = fs::read_to_string("tests/nx/withdraw_lend.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        // println!("{:#?}", dooot)
    }
}
// impl StateSource for Nx {
//     fn get_state(
//         &self,
//         _config: Option<String>,
//         acct_provider: impl AccountProvider,
//         tx: SyncSender<Dooot>,
//         _ts_cache: &impl TimeSeriesCacheLike,
//     ) -> Result<()> {
//         let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
//         let lending_iter =
//             acct_provider.program_accounts(Pubkey::from_str(NX_LENDING_PROGRAM)?, None);
//         let leverage_iter =
//             acct_provider.program_accounts(Pubkey::from_str(NX_LEVERAGE_PROGRAM)?, None);
//
//         let accts_iter = lending_iter.chain(leverage_iter);
//
//         for acct in accts_iter {
//             let raw_data = acct.account.data();
//             let disc = &raw_data[..DISC_BYTE];
//             let data = &raw_data[DISC_BYTE..];
//
//             match disc {
//                 MARGIN_ACC_DISC => {
//                     let info = Self::margin_account_reader(data)?;
//                     println!("{:#?}", info);
//                     let owner = info.owner;
//                     let deposits = info.deposits;
//                     let borrow = info.active_loan;
//                     let loans = info.loans;
//
//                     // for loan in loans.iter() { //todo
//                     for deposit in deposits.iter() {
//                         let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
//                             time,
//                             lending_address_pubkey: Some(acct.pubkey.to_string()), //todo: temp -fix this
//                             mint: deposit.token_mint.clone(),
//                             platform_program_pubkey: acct.account.owner().to_string(),
//                             user_pubkey: owner.clone(),
//                             deposits: deposit.deposit_token,
//                             borrows: deposit.deposit_token,
//                             deposit_shares: None,
//                             borrow_shares: None,
//                             pool_pubkey: acct.pubkey.to_string(),
//                         });
//                         // println!("{:#?}", user_lending_dooot);
//                         tx.send(user_lending_dooot)?;
//                     }
//                     // } //gotta find smt
//                 }
//                 MARGIN_POOL_DISC => {
//                     let info = Self::margin_pool_reader(data)?;
//                     let util_rate = info.borrowed_tokens / info.deposit_tokens;
//                     let borrow_apr = Self::get_borrow_apr(util_rate).to_f64().unwrap_or(0.0);
//                     let supply_apr = Self::get_supply_apr(util_rate).to_f64().unwrap_or(0.0);
//                     let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
//                         time,
//                         mint: info.token_mint.to_string(),
//                         pool_pubkey: acct.pubkey.to_string(),
//                         platform_program_pubkey: acct.account.owner().to_string(),
//                         supply_apr,
//                         supply_value_ratio: Some(info.deposit_interest),
//                         total_deposits: info.deposit_tokens,
//                         borrow_apr,
//                         borrow_value_ratio: Some(info.loan_interest),
//                         total_borrows: info.borrowed_tokens,
//                     });
//                     // println!("{:#?}", global_pool_dooot);
//                     tx.send(global_pool_dooot)?;
//                 }
//                 SOLAYER_POOL_DISC => {
//                     let info = Self::solayer_pool_reader(data)?;
//                     // println!("SOLAYER_POOL_DISC, info {:#?}", info);
//
//                     let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
//                         time,
//                         mint: info.lrt_mint.to_string(),
//                         pool_pubkey: acct.pubkey.to_string(),
//                         platform_program_pubkey: acct.account.owner().to_string(),
//                         supply_apr: 0.0,
//                         supply_value_ratio: Some(Decimal::zero()),
//                         total_deposits: info.amount,
//                         borrow_apr: 0.0,
//                         borrow_value_ratio: Some(Decimal::zero()),
//                         total_borrows: Decimal::zero(),
//                     });
//                     // println!("{:#?}", global_pool_dooot);
//                     tx.send(global_pool_dooot)?;
//                 }
//                 // SOLAYER_ACC_DISC => { //todo test the necessity in state init
//                 //     println!(
//                 //         "SOLAYER_ACC_DISC, acct size {} of {}",
//                 //         raw_data.len(),
//                 //         acct.pubkey
//                 //     );
//                 //     let info = Self::solayer_user_account_reader(data)?;
//                 //     println!("info from position reader{:#?}", info);
//                 //     println!("SOLAYER_ACC_DISC, info {:#?}", info);
//                 //     let user_pubkey = ???;
//                 //
//                 //     let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
//                 //         time,
//                 //         mint: info.lrt_mint.clone(),
//                 //         platform_program_pubkey: ,
//                 //         user_pubkey,
//                 //         deposits: info.amount,
//                 //         borrows: Decimal::zero(),
//                 //         deposit_shares: None,
//                 //         borrow_shares: None,
//                 //         pool_pubkey: acct.pubkey.to_string(),
//                 //     });
//                 //     println!("{:#?}", user_lending_dooot);
//                 //     dooot.push(user_lending_dooot);
//                 // }
//                 POSITION_ACC_DISC => {
//                     let info = Self::position_reader(data)?;
//                     let positions = info.positions;
//                     println!("positions {:#?}", positions);
//                     for pos in positions {
//                         let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
//                             time,
//                             mint: pos.collateral_mint,
//                             platform_program_pubkey: acct.account.owner().to_string(),
//                             user_pubkey: info.owner.to_string(),
//                             deposits: pos.collateral_tokens,
//                             borrows: pos.borrow_tokens,
//                             deposit_shares: None,
//                             borrow_shares: None,
//                             pool_pubkey: acct.pubkey.to_string(),
//                         });
//                         // println!("{:#?}", user_lending_dooot);
//                         tx.send(user_lending_dooot)?;
//                     }
//                 }
//                 LENDING_POOL_DISC => {
//                     let info = Self::lending_pool_reader(data)?;
//                     let formatted_lending_pool = Self::format_lending_pool(&info);
//                     println!("LENDING_POOL_DISC, info {:#?}", formatted_lending_pool);
//
//                     let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
//                         time,
//                         mint: info.token_mint.to_string(),
//                         pool_pubkey: acct.pubkey.to_string(),
//                         platform_program_pubkey: acct.account.owner().to_string(),
//                         supply_apr: formatted_lending_pool.apr.to_f64().unwrap_or(0.0),
//                         supply_value_ratio: Some(formatted_lending_pool.deposit_note_rate),
//                         total_deposits: info.deposit_tokens,
//                         borrow_apr: formatted_lending_pool.borrow_apr.to_f64().unwrap_or(0.0),
//                         borrow_value_ratio: Some(formatted_lending_pool.borrow_note_rate),
//                         total_borrows: info.borrow_tokens,
//                     });
//                     // println!("{:#?}", global_pool_dooot);
//                     tx.send(global_pool_dooot)?
//                 }
//                 _ => continue,
//             }
//         }
//         Ok(())
//     }
//     fn get_name(&self) -> &'static str {
//         "Nx"
//     }
// }
