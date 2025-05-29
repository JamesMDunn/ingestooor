use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use chrono::Utc;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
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
const JUP_ACC_DISC: &[u8] = &[];
const LENDING_POOL_DISC: &[u8] = &[];
const VSOL_USER_ACC: &[u8] = &[];
const FRAG_USER_ACC: &[u8] = &[];
const SOLAYER_USER_ACC: &[u8] = &[];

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
        // compute the borrow APR first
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

        // m = apr * elapsed / 31_536_000 * (borrowed_tokens / 10^6)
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
        // let accts_iter_lend = txn
        //     .iter_accounts()
        //     .filter(|a| a.owner_program == Some(NX_LENDING_PROGRAM));
        // let accts_iter_lev = txn
        //     .iter_accounts()
        // .filter(|a| a.owner_program == Some(NX_LEVERAGE_PROGRAM));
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

                    // for loan in loans.iter() {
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
                    // }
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
    }
    #[tokio::test]
    async fn test_withdraw_lend() {
        let (utils, cache) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/nx/leverage_ssol.json").unwrap();
        // let txn_f = fs::read_to_string("tests/nx/withdraw_lend.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Nx;

        parser
            .invoke(&decoded, &mut dooot, &cache, &utils)
            .await
            .unwrap();
    }
}
