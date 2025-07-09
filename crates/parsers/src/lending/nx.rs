use crate::staking::marinade::SOL_MINT;
use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use chrono::Utc;
use rust_decimal::{Decimal, RoundingStrategy};
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;
use std::sync::mpsc::SyncSender;
use step_ingestooor_idl_gens::nx_lending_gen::nx_lending::accounts::{
    fragmetricPosition, lendingAccount, lendingPool, solayerPool,
};
use step_ingestooor_idl_gens::nx_lending_gen::nx_lending::accounts::{
    position, vSolPool, vSolPosition,
};
use step_ingestooor_idl_gens::nx_leverage_gen::nx_leverage::accounts::{
    jupiterAccount, marginAccount, marginPool,
};
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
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

            let disc = &post[..DISC_BYTE];
            match disc {
                //todo: this gotta be leverage dooot
                FRAG_POSITION_ACC_DISC => {
                    let info = fragmetricPosition::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        // let leverage_user_dooot = LeverageUserDooot {
                        //     time,
                        //     deposit_mint: pos.collateral_mint.to_string(),
                        //     borrow_mint: pos.borrow_mint.to_string(),
                        //     platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                        //     user_pubkey: info.owner.to_string(),
                        //     deposits: Decimal::from(pos.collateral_tokens),
                        //     borrows: Decimal::from(pos.borrow_tokens),
                        //     deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                        //     borrow_shares: Some(Decimal::from(pos.borrow_note)),
                        //     leverage_multiplier: Decimal::from(pos.leverage_multiples),
                        //     market: info.nx_market.to_string(),
                        //     leverage_address_pubkey: None, // -> optional position account pda??
                        // };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                //todo: this gotta be leverage dooot
                SOLAYER_POSITION_ACC_DISC => {
                    let info = position::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        // let leverage_user_dooot = LeverageUserDooot {
                        //     time,
                        //     deposit_mint: pos.collateral_mint.to_string(),
                        //     borrow_mint: pos.borrow_mint.to_string(),
                        //     platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                        //     user_pubkey: info.owner.to_string(),
                        //     deposits: Decimal::from(pos.collateral_tokens),
                        //     borrows: Decimal::from(pos.borrow_tokens),
                        //     deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                        //     borrow_shares: Some(Decimal::from(pos.borrow_note)),
                        //     leverage_multiplier: Decimal::from(pos.leverage_multiples),
                        //     market: info.nx_market.to_string(),
                        //     leverage_address_pubkey: None, // -> optional position account pda??
                        // };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                //todo: this gotta be leverage dooot
                VSOL_POSITION_ACC_DISC => {
                    let info = vSolPosition::deserialize(&mut &post[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        // let leverage_user_dooot = LeverageUserDooot {
                        //     time,
                        //     deposit_mint: pos.collateral_mint.to_string(),
                        //     borrow_mint: pos.borrow_mint.to_string(),
                        //     platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                        //     user_pubkey: info.owner.to_string(),
                        //     deposits: Decimal::from(pos.collateral_tokens),
                        //     borrows: Decimal::from(pos.borrow_tokens),
                        //     deposit_shares: Some(Decimal::from(pos.collateral_note)), //todo : or leverage_tokens?
                        //     borrow_shares: Some(Decimal::from(pos.borrow_note)),
                        //     leverage_multiplier: Decimal::from(pos.leverage_multiples),
                        //     market: info.nx_market.to_string(),
                        //     leverage_address_pubkey: None, // -> optional position account pda??
                        // };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                    }
                }
                MARGIN_ACC_DISC => {
                    let info = marginAccount::deserialize(&mut &post[DISC_BYTE..])?;
                    let deposits = &info.deposits;
                    let borrows = &info.loans;

                    for deposit in deposits {
                        let lending_user_dooot = LendingUserDooot {
                            time,
                            mint: deposit.token_mint.to_string(),
                            platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: Decimal::from(deposit.deposit_token),
                            borrows: if borrows.len() == 1 {
                                Decimal::from(borrows[0].loan_token) //even tho loan is an array, it only has one token every time, checked on the 100+ existing acc
                            } else {
                                Decimal::ZERO
                            },
                            deposit_shares: Some(Decimal::from(deposit.deposit_note)),
                            borrow_shares: if borrows.len() == 1 {
                                Some(Decimal::from(borrows[0].loan_note))
                            } else {
                                None
                            },
                            pool_pubkey: info.leveragefi.to_string(),
                            lending_address_pubkey: Some(acct.pubkey.to_string()),
                        };
                        dooot.push(Dooot::LendingUser(lending_user_dooot));
                        if info.active_collateral.to_string() != "11111111111111111111111111111111"
                        {
                            let lending_user_dooot = LendingUserDooot {
                                time,
                                mint: info.active_collateral.to_string(),
                                platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                                user_pubkey: info.owner.to_string(),
                                deposits: if deposit.token_mint == info.active_collateral {
                                    Decimal::from(deposit.deposit_token)
                                } else {
                                    Decimal::ZERO
                                },
                                borrows: if borrows.len() == 1 {
                                    Decimal::from(borrows[0].loan_token)
                                } else {
                                    Decimal::ZERO
                                },
                                deposit_shares: Some(Decimal::from(info.jlp_notes)),
                                borrow_shares: if borrows.len() == 1 {
                                    //todo: fix this
                                    Some(Decimal::from(borrows[0].loan_note))
                                } else {
                                    None
                                },
                                pool_pubkey: info.leveragefi.to_string(),
                                lending_address_pubkey: Some(acct.pubkey.to_string()),
                            };
                            dooot.push(Dooot::LendingUser(lending_user_dooot));
                        }
                    }
                }
                MARGIN_POOL_DISC => {
                    let info = marginPool::deserialize(&mut &post[DISC_BYTE..])?;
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
                    // let leverage_global = LeverageGlobalDooot {
                    //     time,
                    //     mint: info.token_mint.to_string(),
                    //     platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                    //     total_deposits: Decimal::from(info.deposit_tokens),
                    //     total_borrows: Decimal::from(info.borrowed_tokens),
                    //     supply_apr: 0.0, // -> can be optional???
                    //     borrow_apr: 0.0, // -> can be optional???
                    //     //for the pool's apy calculation in db
                    //     //--
                    //     //calculation:
                    //     // Δt=accrued_until2 −accrued_until1
                    //     // deposit_growth = deposit_interest_2/deposit_interest_1
                    //     // borrow_growth = loan_interest_2/loan_interest_1
                    //     // annualization = seconds_in_year/Δt
                    //     // (supply or borrow)_apr = ((deposit or borrow)_growth^annualization - 1) x 100%
                    //     accured_until: info.accrued_until, //i64
                    //     deposit_interest: Some(Decimal::from(info.deposit_interest)),
                    //     loan_interest: Some(Decimal::from(info.loan_interest)),
                    //     //--
                    //     pool_pubkey: acct.pubkey.to_string(),
                    // };
                    dooot.push(Dooot::LendingGlobal(lending_global));
                }
                JUPITER_ACC_DISC => {
                    // "The jupiter account to receive the leveraged loan tokens" -global
                    let info = jupiterAccount::deserialize(&mut &post[DISC_BYTE..])?;
                    println!("info {:#?} pk: {:?}", info, acct.pubkey.to_string());
                    let program = acct
                        .post_owner_program
                        .context("failed to get program owner")?
                        .to_string();

                    let lending_global_dooot = LendingGlobalDooot {
                        time,
                        mint: info.jlp_mint.to_string(),
                        platform_program_pubkey: program,
                        //todo: ??? jupiter_notes -> it's liability share value... wtf is this acc???
                        // not importantee.. or is it??? is it can be used in some JLP related calculations?? for now? don't think so.. in the future?? maybe...
                        total_deposits: Decimal::from(info.jupiter_notes),
                        total_borrows: Decimal::ZERO,
                        supply_apr: 0.0,
                        borrow_apr: 0.0,
                        supply_value_ratio: None,
                        borrow_value_ratio: None,
                        pool_pubkey: "".to_string(),
                    };
                    dooot.push(Dooot::LendingGlobal(lending_global_dooot));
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

impl StateSource for Nx {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let time = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let lending_iter =
            acct_provider.program_accounts(Pubkey::from_str(NX_LENDING_PROGRAM)?, None);
        let leverage_iter =
            acct_provider.program_accounts(Pubkey::from_str(NX_LEVERAGE_PROGRAM)?, None);

        let accts_iter = lending_iter.chain(leverage_iter);

        for acct in accts_iter {
            let raw_data = acct.account.data();
            let disc = &raw_data[..DISC_BYTE];
            let data = &raw_data[DISC_BYTE..];

            match disc {
                //todo: this gotta be leverage dooot
                FRAG_POSITION_ACC_DISC => {
                    let info = fragmetricPosition::deserialize(&mut &data[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        tx.send(Dooot::LendingUser(lending_user_dooot))?;
                    }
                }
                //todo: this gotta be leverage dooot
                SOLAYER_POSITION_ACC_DISC => {
                    let info = position::deserialize(&mut &data[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        tx.send(Dooot::LendingUser(lending_user_dooot))?;
                    }
                }
                //todo: this gotta be leverage dooot
                VSOL_POSITION_ACC_DISC => {
                    let info = vSolPosition::deserialize(&mut &data[DISC_BYTE..])?;
                    let positions = info.positions;
                    for pos in positions {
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
                        tx.send(Dooot::LendingUser(lending_user_dooot))?;
                    }
                }
                MARGIN_ACC_DISC => {
                    let info = marginAccount::deserialize(&mut &data[DISC_BYTE..])?;
                    let deposits = &info.deposits;
                    let borrows = &info.loans;

                    for deposit in deposits {
                        let lending_user_dooot = LendingUserDooot {
                            time,
                            mint: deposit.token_mint.to_string(),
                            platform_program_pubkey: NX_LEVERAGE_PROGRAM.to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: Decimal::from(deposit.deposit_token),
                            borrows: if borrows.len() == 1 {
                                Decimal::from(borrows[0].loan_token) //even tho loan is an array, it only has one token every time, checked on the 100+ existing acc
                            } else {
                                Decimal::ZERO
                            },
                            deposit_shares: Some(Decimal::from(deposit.deposit_note)),
                            borrow_shares: if borrows.len() == 1 {
                                Some(Decimal::from(borrows[0].loan_note))
                            } else {
                                None
                            },
                            pool_pubkey: info.leveragefi.to_string(),
                            lending_address_pubkey: Some(acct.pubkey.to_string()),
                        };
                        tx.send(Dooot::LendingUser(lending_user_dooot))?;
                        if info.active_collateral.to_string() != "11111111111111111111111111111111"
                        {
                            let lending_user_dooot = LendingUserDooot {
                                time,
                                mint: info.active_collateral.to_string(),
                                platform_program_pubkey: NX_LENDING_PROGRAM.to_string(),
                                user_pubkey: info.owner.to_string(),
                                deposits: if deposit.token_mint == info.active_collateral {
                                    Decimal::from(deposit.deposit_token)
                                } else {
                                    Decimal::ZERO
                                },
                                borrows: if borrows.len() == 1 {
                                    Decimal::from(borrows[0].loan_token)
                                } else {
                                    Decimal::ZERO
                                },
                                deposit_shares: Some(Decimal::from(info.jlp_notes)),
                                borrow_shares: if borrows.len() == 1 {
                                    Some(Decimal::from(borrows[0].loan_note))
                                } else {
                                    None
                                },
                                pool_pubkey: info.leveragefi.to_string(),
                                lending_address_pubkey: Some(acct.pubkey.to_string()),
                            };
                            tx.send(Dooot::LendingUser(lending_user_dooot))?;
                        }
                    }
                }
                MARGIN_POOL_DISC => {
                    let info = marginPool::deserialize(&mut &data[DISC_BYTE..])?;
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
                    tx.send(Dooot::LendingGlobal(lending_global))?;
                }
                JUPITER_ACC_DISC => {
                    println!("acct pk : {:?}", acct.pubkey);
                    let info = jupiterAccount::deserialize(&mut &data[DISC_BYTE..])?;
                    let program = acct.account.owner().to_string();

                    //todo: check this again, cuz looks like a general acc not user specific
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
                    tx.send(Dooot::LendingUser(lending_user_dooot))?;
                }
                LENDING_POOL_DISC => {
                    let info = lendingPool::deserialize(&mut &data[DISC_BYTE..])?;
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
                    tx.send(Dooot::LendingGlobal(lending_global_dooot))?;
                }
                LENDING_ACC_DISC => {
                    let info = lendingAccount::deserialize(&mut &data[DISC_BYTE..])?;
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
                    tx.send(Dooot::LendingUser(lending_user_dooot))?;
                }
                VSOL_POOL_DISC => {
                    // todo: we can represent this with the lending global dooot but it's more suitable as LeverageGlobalDooot imo
                    let info = vSolPool::deserialize(&mut &data[DISC_BYTE..])?;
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
                    tx.send(Dooot::LendingGlobal(lending_global_dooot))?;
                }
                SOLAYER_POOL_DISC => {
                    let info = solayerPool::deserialize(&mut &data[DISC_BYTE..])?;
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
                    tx.send(Dooot::LendingGlobal(lending_global_dooot))?;
                }
                _ => continue,
            }
        }
        Ok(())
    }
    fn get_name(&self) -> &'static str {
        "Nx"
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
        assert_eq!(dooot.len(), 2);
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
        assert_eq!(dooot.len(), 4);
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
        assert_eq!(dooot.len(), 2);
    }
    #[tokio::test]
    async fn test_leverage_add() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/leverage_add.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 5);
    }
    #[tokio::test]
    async fn test_leverage_withdraw1() {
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
        assert_eq!(dooot.len(), 4);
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
        assert_eq!(dooot.len(), 4); //todo: ask quellen -> do we want the zero values, (in order to keep updated the db)
    }
    #[tokio::test]
    async fn test_withdraw_lend() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/withdraw_lend.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 3);
    }
    #[tokio::test]
    async fn test_bune() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/bune.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 2);
    }
}
