use crate::staking::fragmetric_restake::FRAGMETRIC_PROGRAM_ID;
use crate::state_source::AccountProvider;
use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use chrono::Utc;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use solana_sdk::account::{Account, ReadableAccount};
use solana_sdk::pubkey::Pubkey;
use std::collections::{HashMap, HashSet};
use std::iter::Chain;
use std::sync::mpsc::SyncSender;
use step_ingestooor_sdk::utils::step_account_reader::StepAccountReader;
use step_ingestooor_sdk::{
    dooot::{lending::LendingGlobalDooot, Dooot, LendingUserDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{step_utils::StepUtils, util_fns::convert_blocktime_to_micros},
};

const NX_LEVERAGE_PROGRAM: &str = "NXFiKimQN3QSL3CDhCXddyVmLfrai8HK36bHKaAzK7g";
const NX_LENDING_PROGRAM: &str = "EHBN9YKtMmrZhj8JZqyBQRGqyyeHw5xUB1Q5eAHszuMt";
const DISC_BYTE: usize = 8;
const MARGIN_ACC_DISC: &[u8] = &[0x85, 0xdc, 0xad, 0xd5, 0xb3, 0xd3, 0x2b, 0xee];
const MARGIN_POOL_DISC: &[u8] = &[0x8e, 0xff, 0x1c, 0x20, 0xc4, 0xa8, 0xaa, 0xaf];
const LENDING_POOL_DISC: &[u8] = &[0xd0, 0x28, 0xf2, 0x52, 0xba, 0x12, 0x4b, 0x24];
const SOLAYER_POOL_DISC: &[u8] = &[0x65, 0xc0, 0x27, 0xbf, 0x34, 0xa5, 0x46, 0xf6];
const SOLAYER_ACC_DISC: &[u8] = &[0xe6, 0x2e, 0x70, 0xf4, 0x8b, 0x76, 0x44, 0xc0];
const POSITION_ACC_DISC: &[u8] = &[0xaa, 0xbc, 0x8f, 0xe4, 0x7a, 0x40, 0xf7, 0xd0];
const JUP_ACC_DISC: &[u8] = &[];
// const VSOL_USER_ACC: &[u8] = &[];
// const FRAG_USER_ACC: &[u8] = &[];

pub struct Nx;
#[derive(Debug, Clone)]
struct MarginAccount {
    _leveragefi: String,
    owner: String,
    deposits: Vec<CollateralDetail>,
    loans: Vec<LoanDetail>,
    active_loan: String,
    active_collateral: String,
}
#[derive(Debug, Clone)]
struct CollateralDetail {
    token_mint: String,
    deposit_token: Decimal,
}
#[derive(Debug, Clone)]
struct LoanDetail {
    token_mint: String,
    loan_token: Decimal,
}
#[derive(Debug)]
struct MarginPool {
    leveragefi: String,
    vault: String,
    fee_destination: String,
    pool_authority: String,
    token_mint: String,
    token_price_oracle: String,
    borrowed_tokens: Decimal,
    deposit_tokens: Decimal,
    deposit_notes: Decimal,
    loan_notes: Decimal,
    deposit_interest: Decimal,
    loan_interest: Decimal,
    protocol_fee: Decimal,
    accrued_until: u64,
    utilization_flag: u8,
}
#[derive(Debug, Clone)]
struct FormattedLendingPool {
    pub apr: Decimal,
    pub borrow_apr: Decimal,
    pub deposit_note_num: Decimal,
    pub deposited_token_num: Decimal,
    pub deposit_note_rate: Decimal,
    pub borrow_note_num: Decimal,
    pub borrowed_token_num: Decimal,
    pub borrow_note_rate: Decimal,
    pub deposit_interest: Decimal,
    pub borrow_interest: Decimal,
}
#[derive(Debug, Clone)]
struct LendingPool {
    pub nx_market: String,
    pub token_mint: String,
    pub borrow_tokens: Decimal,
    pub borrow_notes: Decimal,
    pub deposit_tokens: Decimal,
    pub deposit_notes: Decimal,
    pub deposit_interest: Decimal,
    pub borrow_interest: Decimal,
    pub protocol_fee: Decimal,
    pub accrued_until: i64,
    pub utilization_flag: Decimal,
    pub interest_rate_configs: Vec<InterestRateData>,
}
#[derive(Debug, Clone)]
struct InterestRateData {
    pub utilization_rate: i32,
    pub k_value: i32,
    pub b_value: i32,
}

#[derive(Debug)]
struct SolayerPool {
    pub nx_market: String,
    pub lrt_mint: String,
    pub amount: Decimal,
    pub total_nx_slayer_points: Decimal,
    pub last_update_time: u64,
}
#[derive(Debug)]
struct SolayerUserAccount {
    pub nx_market: String,
    pub lrt_mint: String,
    pub amount: Decimal,
    pub nx_slayer_points: Decimal,
    pub last_update_time: u64,
    pub withdrawal_sol_amounts: Vec<Decimal>,
}

#[derive(Debug, Clone, Copy)]
pub enum PositionType {
    Normal,
    Solayer,
    Fragmetric,
}

impl PositionType {
    fn from_u8(tag: u8) -> Result<PositionType> {
        match tag {
            0 => Ok(PositionType::Normal),
            1 => Ok(PositionType::Solayer),
            2 => Ok(PositionType::Fragmetric),
            _ => Err(anyhow!("Unknown PositionType variant: {}", tag)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PositionDetail {
    pub collateral_mint: String,
    pub borrow_mint: String,
    pub leverage_mint: String,
    pub collateral_note: Decimal,
    pub collateral_tokens: Decimal,
    pub borrow_note: Decimal,
    pub borrow_tokens: Decimal,
    pub leverage_note: Decimal,
    pub leverage_tokens: Decimal,
    pub liquidation_flag: Decimal,
    pub leverage_multiples: Decimal,
    pub position_type: PositionType,
}

#[derive(Debug, Clone)]
pub struct Position {
    pub nx_market: String,
    pub owner: String,
    pub positions: Vec<PositionDetail>,
    pub swap_temp: Vec<u8>,
}

impl Nx {
    fn margin_account_reader(data: &[u8]) -> Result<MarginAccount> {
        let mut reader = StepAccountReader::new(data);

        let _leveragefi = reader.read_next_pubkey()?.to_string();
        let owner = reader.read_next_pubkey()?.to_string();

        let deposit_count = reader.read_next_le_u32()? as usize;
        let mut deposits = Vec::with_capacity(deposit_count);
        for _ in 0..deposit_count {
            let token_mint = reader.read_next_pubkey()?.to_string();
            let _deposit_note = reader.read_next_le_u64()?;
            let deposit_token = Decimal::from(reader.read_next_le_u64()?);
            let _market_value = reader.read_next_le_u64()?;
            deposits.push(CollateralDetail {
                token_mint,
                deposit_token,
            });
        }

        let loan_count = reader.read_next_le_u32()? as usize;
        let mut loans = Vec::with_capacity(loan_count);
        for _ in 0..loan_count {
            let token_mint = reader.read_next_pubkey()?.to_string();
            let _loan_note = reader.read_next_le_u64()?;
            let loan_token = Decimal::from(reader.read_next_le_u64()?);
            let _loan_value = reader.read_next_le_u64()?;
            loans.push(LoanDetail {
                token_mint,
                loan_token,
            });
        }

        let _leverage = reader.read_next_le_u64()?;
        let _jlp_notes = reader.read_next_le_u64()?;

        let active_loan = reader.read_next_pubkey()?.to_string();
        let active_collateral = reader.read_next_pubkey()?.to_string();

        Ok(MarginAccount {
            _leveragefi,
            owner,
            deposits,
            loans,
            active_loan,
            active_collateral,
        })
    }
    fn margin_pool_reader(data: &[u8]) -> Result<MarginPool> {
        let mut reader = StepAccountReader::new(data);

        let leveragefi = reader.read_next_pubkey()?.to_string();
        let vault = reader.read_next_pubkey()?.to_string();
        let fee_destination = reader.read_next_pubkey()?.to_string();
        let pool_authority = reader.read_next_pubkey()?.to_string();
        let token_mint = reader.read_next_pubkey()?.to_string();
        let token_price_oracle = reader.read_next_pubkey()?.to_string();

        let borrowed_tokens = Decimal::from(reader.read_next_le_u64()?);
        let deposit_tokens = Decimal::from(reader.read_next_le_u64()?);
        let deposit_notes = Decimal::from(reader.read_next_le_u64()?);
        let loan_notes = Decimal::from(reader.read_next_le_u64()?);
        let deposit_interest = Decimal::from(reader.read_next_le_u64()?);
        let loan_interest = Decimal::from(reader.read_next_le_u64()?);
        let protocol_fee = Decimal::from(reader.read_next_le_u64()?);

        let accrued_until = reader.read_next_le_u64()?;
        let utilization_flag = reader.read_next_single_byte()?;

        Ok(MarginPool {
            leveragefi,
            vault,
            fee_destination,
            pool_authority,
            token_mint,
            token_price_oracle,
            borrowed_tokens,
            deposit_tokens,
            deposit_notes,
            loan_notes,
            deposit_interest,
            loan_interest,
            protocol_fee,
            accrued_until,
            utilization_flag,
        })
    }
    fn solayer_pool_reader(data: &[u8]) -> Result<SolayerPool> {
        let mut reader = StepAccountReader::new(data);

        let nx_market = reader.read_pubkey()?.to_string();

        reader.move_index_to(32);
        let lrt_mint = reader.read_pubkey()?.to_string();

        reader.move_index_to(64);
        let amount = Decimal::from(reader.read_next_le_u64()?);

        reader.move_index_to(72);
        let total_nx_slayer_points = Decimal::from(reader.read_next_le_u64()?);

        reader.move_index_to(80);
        let last_update_time = reader.read_next_le_u64()?;

        Ok(SolayerPool {
            nx_market,
            lrt_mint,
            amount,
            total_nx_slayer_points,
            last_update_time,
        })
    }
    pub fn position_reader(data: &[u8]) -> Result<Position> {
        let mut reader = StepAccountReader::new(data);

        // 1) Two Pubkeys: nxMarket (32 bytes) + owner (32 bytes)
        let nx_market = reader.read_next_pubkey()?.to_string();
        let owner = reader.read_next_pubkey()?.to_string();

        // 2) "positions: Vec<PositionDetail>" → first a u32 length
        let positions_count = reader.read_next_le_u32()? as usize;
        let mut positions = Vec::with_capacity(positions_count);

        // 3) For each PositionDetail, read fields in order:
        for _ in 0..positions_count {
            //   a) collateralMint, borrowMint, leverageMint (each 32‐byte Pubkey)
            let collateral_mint = reader.read_next_pubkey()?.to_string();
            let borrow_mint = reader.read_next_pubkey()?.to_string();
            let leverage_mint = reader.read_next_pubkey()?.to_string();

            //   b) Eight u64s → Decimal::from(u64)
            let collateral_note = Decimal::from(reader.read_next_le_u64()?);
            let collateral_tokens = Decimal::from(reader.read_next_le_u64()?);
            let borrow_note = Decimal::from(reader.read_next_le_u64()?);
            let borrow_tokens = Decimal::from(reader.read_next_le_u64()?);
            let leverage_note = Decimal::from(reader.read_next_le_u64()?);
            let leverage_tokens = Decimal::from(reader.read_next_le_u64()?);
            let liquidation_flag = Decimal::from(reader.read_next_le_u64()?);
            let leverage_multiples = Decimal::from(reader.read_next_le_u64()?);

            //   c) positionType: Borsh‐encoded as a u32 variant index
            let variant_idx = reader.read_next_le_u8()?;
            let position_type = PositionType::from_u8(variant_idx)?;

            positions.push(PositionDetail {
                collateral_mint,
                borrow_mint,
                leverage_mint,
                collateral_note,
                collateral_tokens,
                borrow_note,
                borrow_tokens,
                leverage_note,
                leverage_tokens,
                liquidation_flag,
                leverage_multiples,
                position_type,
            });
        }

        // 4) Everything left in `data` is swapTemp (2048 bytes total minus what we've read).
        let mut swap_temp = Vec::new();
        // We rely on StepAccountReader having a `get_index()` method that returns the current byte offset.
        let bytes_read = reader.index();
        if bytes_read > data.len() {
            return Err(anyhow!(
                "position_reader: somehow read {} bytes on a {}‐byte buffer",
                bytes_read,
                data.len()
            ));
        }
        // Copy the remainder into `swap_temp`
        let remaining = &data[bytes_read..];
        swap_temp.extend_from_slice(remaining);

        Ok(Position {
            nx_market,
            owner,
            positions,
            swap_temp,
        })
    }
    fn solayer_user_account_reader(data: &[u8]) -> Result<SolayerUserAccount> {
        let mut reader = StepAccountReader::new(data);

        let nx_market = reader.read_pubkey()?.to_string();

        reader.move_index_to(32);
        let lrt_mint = reader.read_pubkey()?.to_string();

        reader.move_index_to(64);
        let amount = Decimal::from(reader.read_next_le_u64()?);

        reader.move_index_to(72);
        let nx_slayer_points = Decimal::from(reader.read_next_le_u64()?);

        reader.move_index_to(80);
        let last_update_time = reader.read_next_le_u64()?;

        reader.move_index_to(92);
        let outer_count = reader.read_next_le_u32()? as usize;
        let mut sol_amounts = Vec::new();
        // iterate over each inner vec
        for _ in 0..outer_count {
            let inner_count = reader.read_next_le_u32()? as usize;
            for _ in 0..inner_count {
                // skip stakeAccount pubkey
                let _ = reader.read_pubkey()?;
                // read solAmount
                let sol_amount = Decimal::from(reader.read_next_le_u64()?);
                sol_amounts.push(sol_amount);
            }
        }

        Ok(SolayerUserAccount {
            nx_market,
            lrt_mint,
            amount,
            nx_slayer_points,
            last_update_time,
            withdrawal_sol_amounts: sol_amounts,
        })
    }
    fn lending_pool_reader(data: &[u8]) -> Result<LendingPool> {
        let mut reader = StepAccountReader::new(data);

        let nx_market = reader.read_next_pubkey()?.to_string();
        let token_mint = reader.read_next_pubkey()?.to_string();

        let borrow_tokens = Decimal::from(reader.read_next_le_u64()?);
        let borrow_notes = Decimal::from(reader.read_next_le_u64()?);
        let deposit_tokens = Decimal::from(reader.read_next_le_u64()?);
        let deposit_notes = Decimal::from(reader.read_next_le_u64()?);
        let deposit_interest = Decimal::from(reader.read_next_le_u64()?);
        let borrow_interest = Decimal::from(reader.read_next_le_u64()?);
        let protocol_fee = Decimal::from(reader.read_next_le_u64()?);

        let accrued_until = {
            let raw = reader.read_next_le_u64()?;
            raw as i64
        };

        let utilization_flag = {
            let lo = reader.read_next_single_byte()? as u16;
            let hi = reader.read_next_single_byte()? as u16;
            Decimal::from((hi << 8) | lo)
        };

        let cfg_count = reader.read_next_le_u32()? as usize;
        let mut interest_rate_configs = Vec::with_capacity(cfg_count);
        for _ in 0..cfg_count {
            let utilization_rate = reader.read_next_le_u32()? as i32;
            let k_value = reader.read_next_le_u32()? as i32;
            let b_value = reader.read_next_le_u32()? as i32;
            interest_rate_configs.push(InterestRateData {
                utilization_rate,
                k_value,
                b_value,
            });
        }

        Ok(LendingPool {
            nx_market,
            token_mint,
            borrow_tokens,
            borrow_notes,
            deposit_tokens,
            deposit_notes,
            deposit_interest,
            borrow_interest,
            protocol_fee,
            accrued_until,
            utilization_flag,
            interest_rate_configs,
        })
    }
    fn get_borrow_apr(util_rate: Decimal) -> Decimal {
        // if util <= 0.8: APR = util * 0.125 + 0.1, else APR = util * 1.25 - 0.8
        if util_rate <= Decimal::new(8, 1) {
            (util_rate * Decimal::new(125, 3) + Decimal::new(1, 1))
                .round_dp_with_strategy(4, RoundingStrategy::ToZero)
        } else {
            (util_rate * Decimal::new(125, 2) - Decimal::new(8, 1))
                .round_dp_with_strategy(4, RoundingStrategy::ToZero)
        }
    }
    fn get_supply_apr(util_rate: Decimal) -> Decimal {
        //todo: look at this this is shady
        let borrow_apr = Self::get_borrow_apr(util_rate);

        // supply APR = borrow APR * utilization, rounded DOWN to 4 dp
        (borrow_apr * util_rate).round_dp_with_strategy(4, RoundingStrategy::ToZero)
    }

    fn get_m(pool: &MarginPool) -> Decimal {
        let util_rate = if pool.deposit_tokens.is_zero() {
            Decimal::ZERO
        } else {
            pool.borrowed_tokens / pool.deposit_tokens
        };
        let apr = Self::get_borrow_apr(util_rate);

        // time since last accrual in seconds
        let now = Utc::now().timestamp() as u64;
        let elapsed = Decimal::from(now - pool.accrued_until);

        // m = apr * elapsed / 31_536_000 * (borrowed_tokens / 10^6) - m is the interest amount you owe on your borrow (interest accured)
        apr.checked_mul(elapsed)
            .unwrap()
            .checked_div(Decimal::new(31_536_000, 0))
            .unwrap()
            .checked_mul(pool.borrowed_tokens / Decimal::new(10_i64.pow(6), 0))
            .unwrap()
    }

    fn get_loan_interest(pool: &MarginPool) -> Decimal {
        // pool.loan_interest is an integer scaled by 10^6
        let base = pool.loan_interest / Decimal::new(10_i64.pow(6), 0);
        base + Self::get_m(pool)
    }

    fn get_deposit_interest(pool: &MarginPool) -> Decimal {
        let base = pool.deposit_interest / Decimal::new(10_i64.pow(6), 0);
        base + Self::get_m(pool)
    }

    fn get_supply_note_rate(pool: &MarginPool) -> Decimal {
        let deposit_interest = Self::get_deposit_interest(pool);
        let tokens = pool.deposit_tokens / Decimal::new(10_i64.pow(6), 0);
        let notes = pool.deposit_notes / Decimal::new(10_i64.pow(6), 0);

        (tokens + deposit_interest) / notes
    }

    fn get_borrow_note_rate(pool: &MarginPool) -> Decimal {
        let loan_interest = Self::get_loan_interest(pool);
        let tokens = pool.borrowed_tokens / Decimal::new(10_i64.pow(6), 0);
        let notes = pool.loan_notes / Decimal::new(10_i64.pow(6), 0);

        (tokens + loan_interest) / notes
    }

    fn format_lending_pool(pool: &LendingPool) -> FormattedLendingPool {
        // Raw values
        let o = pool.deposit_notes;
        let n = if pool.deposit_tokens.is_zero() {
            Decimal::ONE
        } else {
            pool.deposit_tokens
        };
        let i = pool.borrow_notes;
        let r = pool.borrow_tokens;

        // utilization ratio rounded DOWN to 4 dp
        let a = (r / n).round_dp_with_strategy(4, RoundingStrategy::ToZero);

        // find appropriate interest‐rate config
        let cfg = pool
            .interest_rate_configs
            .iter()
            .find(|c| a <= Decimal::from(c.utilization_rate));

        // borrow APR: k * util + b, rounded DOWN to 4 dp
        let s = if let Some(c) = cfg {
            // turn the raw ints into Decimal
            let k: Decimal = c.k_value.into(); // From<i32> is implemented
            let b: Decimal = c.b_value.into();

            // now the arithmetic is all Decimal → Decimal
            (k * a + b).round_dp_with_strategy(4, RoundingStrategy::ToZero)
        } else {
            Decimal::ZERO
        };

        // APR = s * a, rounded DOWN to 4 dp
        let c_apr = (s * a).round_dp_with_strategy(4, RoundingStrategy::ToZero);

        // accrued‐time in seconds
        let now = Utc::now().timestamp();
        let g = Decimal::from(now - pool.accrued_until);

        // protocol fee fraction
        let p = pool.protocol_fee / Decimal::new(100_000, 0);

        let v = 9u32;

        // h = r * s * g / 31_536_000, rounded DOWN to M dp
        let h = (r * s * g / Decimal::new(31_536_000, 0))
            .round_dp_with_strategy(v, RoundingStrategy::ToZero);

        // y = h + loan_interest, rounded UP to M dp
        let y =
            (h + pool.borrow_interest).round_dp_with_strategy(v, RoundingStrategy::AwayFromZero);

        // k = (1 - p) * h + deposit_interest, rounded DOWN to M dp
        let k = ((Decimal::ONE - p) * h + pool.deposit_interest)
            .round_dp_with_strategy(v, RoundingStrategy::ToZero);

        // P = (r + y) / i, rounded UP to 9 dp
        let i_nonzero = if i.is_zero() { Decimal::ONE } else { i };
        let z = ((r + y) / i_nonzero).round_dp_with_strategy(9, RoundingStrategy::AwayFromZero);

        // w = (n + k) / o, rounded DOWN to 9 dp
        let o_nonzero = if o.is_zero() { Decimal::ONE } else { o };
        let w = ((n + k) / o_nonzero).round_dp_with_strategy(9, RoundingStrategy::ToZero);

        FormattedLendingPool {
            apr: c_apr,
            borrow_apr: s,
            deposit_note_num: o,
            deposited_token_num: n,
            deposit_note_rate: w,
            borrow_note_num: i,
            borrowed_token_num: r,
            borrow_note_rate: z,
            deposit_interest: k,
            borrow_interest: y,
        }
    }
}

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
        let accts_iter = txn.iter_accounts().filter(|a| match a.owner_program {
            Some(p) if p == NX_LENDING_PROGRAM || p == NX_LEVERAGE_PROGRAM => true,
            _ => false,
        });

        for acct in accts_iter {
            let Some(post) = acct.unpack_post_datum()? else {
                log::warn!(
                    "No post datum for MarginFi acct {}, may be closed",
                    acct.pubkey
                );
                continue;
            };
            println!("post {:?} {}", post.len(), acct.pubkey);

            let disc = &post[..DISC_BYTE];
            let data = &post[DISC_BYTE..];
            match disc {
                MARGIN_ACC_DISC => {
                    let info = Self::margin_account_reader(data)?;
                    println!("{:#?}", info);
                    let owner = info.owner;
                    let deposits = info.deposits;
                    let borrow = info.active_loan;
                    let loans = info.loans;

                    // for loan in loans.iter() { //todo
                    for deposit in deposits.iter() {
                        let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                            time,
                            mint: deposit.token_mint.clone(),
                            platform_program_pubkey: acct
                                .owner_program
                                .expect("cannot parsed the owner pid")
                                .to_string(),
                            user_pubkey: owner.clone(),
                            deposits: deposit.deposit_token,
                            borrows: deposit.deposit_token,
                            deposit_shares: None,
                            borrow_shares: None,
                            pool_pubkey: acct.pubkey.to_string(),
                        });
                        println!("{:#?}", user_lending_dooot);
                        dooot.push(user_lending_dooot);
                    }
                    // } //gotta find smt
                }
                MARGIN_POOL_DISC => {
                    let info = Self::margin_pool_reader(data)?;
                    let util_rate = info.borrowed_tokens / info.deposit_tokens;
                    let borrow_apr = Self::get_borrow_apr(util_rate).to_f64().unwrap_or(0.0);
                    let supply_apr = Self::get_supply_apr(util_rate).to_f64().unwrap_or(0.0);
                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.owner_program.unwrap().to_string(),
                        supply_apr,
                        supply_value_ratio: Some(Decimal::from(info.deposit_interest)),
                        total_deposits: info.deposit_tokens,
                        borrow_apr,
                        borrow_value_ratio: Some(Decimal::from(info.loan_interest)),
                        total_borrows: info.borrowed_tokens,
                    });
                    println!("{:#?}", global_pool_dooot);
                    dooot.push(global_pool_dooot);
                }
                SOLAYER_POOL_DISC => {
                    let info = Self::solayer_pool_reader(data)?;
                    println!("SOLAYER_POOL_DISC, acct size {}", post.len());
                    println!("SOLAYER_POOL_DISC, info {:#?}", info);

                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.lrt_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.owner_program.unwrap().to_string(),
                        supply_apr: 0.0,
                        supply_value_ratio: Some(Decimal::zero()),
                        total_deposits: info.amount,
                        borrow_apr: 0.0,
                        borrow_value_ratio: Some(Decimal::zero()),
                        total_borrows: Decimal::zero(),
                    });
                    println!("{:#?}", global_pool_dooot);
                    dooot.push(global_pool_dooot);
                }
                SOLAYER_ACC_DISC => {
                    println!(
                        "SOLAYER_ACC_DISC, acct size {} of {}",
                        post.len(),
                        acct.pubkey
                    );
                    let info = Self::solayer_user_account_reader(data)?;
                    println!("info from position reader{:#?}", info);
                    println!("SOLAYER_ACC_DISC, info {:#?}", info);
                    let user_pubkey = txn
                        .get_first_signer()
                        .ok_or(anyhow!("Unreachable - No signer?"))?;

                    let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                        time,
                        mint: info.lrt_mint.clone(),
                        platform_program_pubkey: acct
                            .owner_program
                            .expect("cannot parsed the owner pid")
                            .to_string(),
                        user_pubkey,
                        deposits: info.amount,
                        borrows: Decimal::zero(),
                        deposit_shares: None,
                        borrow_shares: None,
                        pool_pubkey: acct.pubkey.to_string(),
                    });
                    println!("{:#?}", user_lending_dooot);
                    dooot.push(user_lending_dooot);
                }
                POSITION_ACC_DISC => {
                    println!(
                        "SOLAYER_ACC_DISC, acct size {} of {}",
                        post.len(),
                        acct.pubkey
                    );
                    let info = Self::position_reader(data)?;
                    let positions = info.positions;

                    for pos in positions {
                        let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                            time,
                            mint: pos.collateral_mint,
                            platform_program_pubkey: acct
                                .owner_program
                                .expect("cannot parsed the owner pid")
                                .to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: pos.collateral_tokens,
                            borrows: pos.borrow_tokens,
                            deposit_shares: None,
                            borrow_shares: None,
                            pool_pubkey: acct.pubkey.to_string(),
                        });
                        println!("{:#?}", user_lending_dooot);
                        dooot.push(user_lending_dooot);
                    }
                }
                LENDING_POOL_DISC => {
                    println!(
                        "LENDING_POOL_DISC, acct size {} of {}",
                        post.len(),
                        acct.pubkey
                    );
                    let info = Self::lending_pool_reader(&data)?;
                    let formatted_lending_pool = Self::format_lending_pool(&info);
                    println!("LENDING_POOL_DISC, info {:#?}", formatted_lending_pool);

                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.owner_program.unwrap().to_string(),
                        supply_apr: formatted_lending_pool.apr.to_f64().unwrap_or(0.0),
                        supply_value_ratio: Some(Decimal::from(
                            formatted_lending_pool.deposit_note_rate,
                        )),
                        total_deposits: info.deposit_tokens,
                        borrow_apr: formatted_lending_pool.borrow_apr.to_f64().unwrap_or(0.0),
                        borrow_value_ratio: Some(Decimal::from(
                            formatted_lending_pool.borrow_note_rate,
                        )),
                        total_borrows: info.borrow_tokens,
                    });
                    println!("{:#?}", global_pool_dooot);
                    dooot.push(global_pool_dooot);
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
            if raw_data.len() == 2048 {
                println!(
                    "SOLAYER_ACC_DISC, acct size {} of {}",
                    raw_data.len(),
                    acct.pubkey
                );
                let info = Self::solayer_user_account_reader(data)?;
                println!("SOLAYER_ACC_DISC, info {:#?}", info);

                // let user_pubkey; //todo
                let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                    time,
                    mint: info.lrt_mint.clone(),
                    platform_program_pubkey: acct.account.owner().to_string(),
                    user_pubkey: "me".to_string(), //todo
                    deposits: info.amount,
                    borrows: Decimal::zero(),
                    deposit_shares: None,
                    borrow_shares: None,
                    pool_pubkey: acct.pubkey.to_string(),
                });
                println!("{:#?}", user_lending_dooot);
                tx.send(user_lending_dooot)?;
            }
            match disc {
                MARGIN_ACC_DISC => {
                    let info = Self::margin_account_reader(data)?;
                    println!("{:#?}", info);
                    let owner = info.owner;
                    let deposits = info.deposits;
                    let borrow = info.active_loan;
                    let loans = info.loans;

                    // for loan in loans.iter() { //todo
                    for deposit in deposits.iter() {
                        let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                            time,
                            mint: deposit.token_mint.clone(),
                            platform_program_pubkey: acct.account.owner().to_string(),
                            user_pubkey: owner.clone(),
                            deposits: deposit.deposit_token,
                            borrows: deposit.deposit_token,
                            deposit_shares: None,
                            borrow_shares: None,
                            pool_pubkey: acct.pubkey.to_string(),
                        });
                        println!("{:#?}", user_lending_dooot);
                        tx.send(user_lending_dooot)?;
                    }
                    // } //gotta find smt
                }
                MARGIN_POOL_DISC => {
                    let info = Self::margin_pool_reader(data)?;
                    let util_rate = info.borrowed_tokens / info.deposit_tokens;
                    let borrow_apr = Self::get_borrow_apr(util_rate).to_f64().unwrap_or(0.0);
                    let supply_apr = Self::get_supply_apr(util_rate).to_f64().unwrap_or(0.0);
                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.account.owner().to_string(),
                        supply_apr,
                        supply_value_ratio: Some(Decimal::from(info.deposit_interest)),
                        total_deposits: info.deposit_tokens,
                        borrow_apr,
                        borrow_value_ratio: Some(Decimal::from(info.loan_interest)),
                        total_borrows: info.borrowed_tokens,
                    });
                    println!("{:#?}", global_pool_dooot);
                    tx.send(global_pool_dooot)?;
                }
                SOLAYER_POOL_DISC => {
                    let info = Self::solayer_pool_reader(data)?;
                    println!("SOLAYER_POOL_DISC, acct size {}", raw_data.len());
                    println!("SOLAYER_POOL_DISC, info {:#?}", info);

                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.lrt_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.account.owner().to_string(),
                        supply_apr: 0.0,
                        supply_value_ratio: Some(Decimal::zero()),
                        total_deposits: info.amount,
                        borrow_apr: 0.0,
                        borrow_value_ratio: Some(Decimal::zero()),
                        total_borrows: Decimal::zero(),
                    });
                    println!("{:#?}", global_pool_dooot);
                    tx.send(global_pool_dooot)?;
                }
                // SOLAYER_ACC_DISC => { //todo test the necessity in state init
                //     println!(
                //         "SOLAYER_ACC_DISC, acct size {} of {}",
                //         raw_data.len(),
                //         acct.pubkey
                //     );
                //     let info = Self::solayer_user_account_reader(data)?;
                //     println!("info from position reader{:#?}", info);
                //     println!("SOLAYER_ACC_DISC, info {:#?}", info);
                //     let user_pubkey = ???;
                //
                //     let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                //         time,
                //         mint: info.lrt_mint.clone(),
                //         platform_program_pubkey: ,
                //         user_pubkey,
                //         deposits: info.amount,
                //         borrows: Decimal::zero(),
                //         deposit_shares: None,
                //         borrow_shares: None,
                //         pool_pubkey: acct.pubkey.to_string(),
                //     });
                //     println!("{:#?}", user_lending_dooot);
                //     dooot.push(user_lending_dooot);
                // }
                POSITION_ACC_DISC => {
                    println!(
                        "SOLAYER_ACC_DISC, acct size {} of {}",
                        raw_data.len(),
                        acct.pubkey
                    );
                    let info = Self::position_reader(data)?;
                    let positions = info.positions;

                    for pos in positions {
                        let user_lending_dooot = Dooot::LendingUser(LendingUserDooot {
                            time,
                            mint: pos.collateral_mint,
                            platform_program_pubkey: acct.account.owner().to_string(),
                            user_pubkey: info.owner.to_string(),
                            deposits: pos.collateral_tokens,
                            borrows: pos.borrow_tokens,
                            deposit_shares: None,
                            borrow_shares: None,
                            pool_pubkey: acct.pubkey.to_string(),
                        });
                        println!("{:#?}", user_lending_dooot);
                        tx.send(user_lending_dooot)?;
                    }
                }
                LENDING_POOL_DISC => {
                    println!(
                        "LENDING_POOL_DISC, acct size {} of {}",
                        raw_data.len(),
                        acct.pubkey
                    );
                    let info = Self::lending_pool_reader(&data)?;
                    let formatted_lending_pool = Self::format_lending_pool(&info);
                    println!("LENDING_POOL_DISC, info {:#?}", formatted_lending_pool);

                    let global_pool_dooot = Dooot::LendingGlobal(LendingGlobalDooot {
                        time,
                        mint: info.token_mint.to_string(),
                        pool_pubkey: acct.pubkey.to_string(),
                        platform_program_pubkey: acct.account.owner().to_string(),
                        supply_apr: formatted_lending_pool.apr.to_f64().unwrap_or(0.0),
                        supply_value_ratio: Some(Decimal::from(
                            formatted_lending_pool.deposit_note_rate,
                        )),
                        total_deposits: info.deposit_tokens,
                        borrow_apr: formatted_lending_pool.borrow_apr.to_f64().unwrap_or(0.0),
                        borrow_value_ratio: Some(Decimal::from(
                            formatted_lending_pool.borrow_note_rate,
                        )),
                        total_borrows: info.borrow_tokens,
                    });
                    println!("{:#?}", global_pool_dooot);
                    tx.send(global_pool_dooot)?
                }
                _ => continue,
            }
        }
        anyhow::Ok(())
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
        let txn_f = fs::read_to_string("tests/nx/lend_deposit_sol.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
        println!("{:#?}", dooot);
        assert_eq!(dooot.len(), 2);
    }
    #[tokio::test]
    async fn test_leverage_add() {
        //todo check this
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
        println!("{:#?}", dooot)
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
        println!("{:#?}", dooot)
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
        println!("{:#?}", dooot)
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
        println!("{:#?}", dooot)
    }
}
