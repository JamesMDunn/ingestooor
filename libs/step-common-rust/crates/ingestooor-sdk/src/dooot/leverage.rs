use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;


#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "LeverageGlobal")]
#[clickhouse(
    table = "incoming_leverage_global_dooot",
    queue = "leverage_global_dooot",
    flush_ms = 5000
)]
pub struct LeverageGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub total_deposits: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub total_borrows: Decimal,
    #[ts(type = "number", optional)]
    pub supply_apr: Option<f64>, // -> can be optional???
    #[ts(type = "number", optional)]
    pub borrow_apr: Option<f64>, // -> can be optional???
    //for the pool's apy calculation in db
    //--
    //calculation:
    // Δt=accrued_until2 −accrued_until1
    // deposit_growth = deposit_interest_2/deposit_interest_1
    // borrow_growth = loan_interest_2/loan_interest_1
    // annualization = seconds_in_year/Δt
    // (supply or borrow)_apr = ((deposit or borrow)_growth^annualization - 1) x 100%
    #[ts(type = "number", optional)]
    pub accured_until: Option<i64>, //or decimal??
    #[ts(type = "number", optional)]
    pub deposit_interest: Option<Decimal>,
    #[ts(type = "number", optional)]
    pub loan_interest: Option<Decimal>,
    //--
    #[topic]
    pub pool_pubkey: String,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_leverage_user_dooot",
    queue = "leverage_user_dooot",
    flush_ms = 2000
)]
#[dooot(name = "LeverageUser")]
pub struct LeverageUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    #[topic]
    pub user_pubkey: String,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposits: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrows: Decimal,
    /// Decimal
    #[ts(type = "number", optional)]
    pub deposit_shares: Option<Decimal>,
    /// Decimal
    #[ts(type = "number", optional)]
    pub borrow_shares: Option<Decimal>,
    #[ts(type = "number")]
    pub leverage_multiplier: Decimal,
    #[topic]
    pub market: String,
    #[ts(optional)]
    pub leverage_address_pubkey: Option<String>, // -> optional position account pda??
}
