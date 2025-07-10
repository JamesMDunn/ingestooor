use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    postgres_types::ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_ps_nx_vsol_pool_dooot",
    queue = "ps_nx_vsol_pool_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxVSolPool")]
pub struct PSNxVSolPoolDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub nx_market: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub vsol_leverage_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub vsol_leverage_notes: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub vsol_points: Decimal,
    /// rate = (vsol_points_new - vsol_points_old)/vsol_leverage_notes
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub last_vsol_point_per_leverage_note: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub vsol_points_fee_claimable: Decimal,
    #[ts(type = "number")]
    pub last_vsol_point_update_time: i64,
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
    table = "incoming_ps_nx_lending_pool_dooot",
    queue = "ps_nx_lending_pool_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxLendingPool")]
pub struct PSNxLendingPoolDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub nx_market: String,
    #[topic]
    pub token_mint: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_tokens: Decimal,

    /// The total amount of notes issued to borrowers
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_notes: Decimal,

    /// The total amount of tokens available
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_tokens: Decimal,

    /// The total amount of notes issued to depositors
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_notes: Decimal,

    /// Deposit interest rate
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_interest: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_interest: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub protocol_fee: Decimal,

    /// The time the interest was last accrued
    #[ts(type = "number")]
    pub accrued_until: i64,

    /// Utilization rate flag
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub utilization_flag: Decimal,
    pub interest_rate_configs: Vec<InterestRateData>,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    postgres_types::ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_ps_nx_lending_account_dooot",
    queue = "ps_nx_lending_account_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxLendingAccount")]
pub struct PSNxLendingAccountDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub nx_market: String,
    #[topic]
    pub owner: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_notes: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub last_note_rate: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub total_reward: Decimal,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    postgres_types::ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_ps_nx_solayer_pool_dooot",
    queue = "ps_nx_solayer_pool_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxSolayerPool")]
pub struct PSNxSolayerPoolDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub nx_market: String,
    #[topic]
    pub lrt_mint: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub amount: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub total_nx_solayer_points: Decimal,
    #[ts(type = "number")]
    pub last_update_time: i64,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    postgres_types::ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_ps_nx_jupiter_account_dooot",
    queue = "ps_nx_jupiter_account_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxJupiterAccount")]
pub struct PSNxJupiterAccountDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub leveragefi: String,
    #[topic]
    pub admin: String,
    #[topic]
    pub jlp_mint: String,
    #[topic]
    pub jlp_account: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub jupiter_notes: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub jlp_position: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub enum PositionType {
    Fragmetric,
    Solayer,
    #[default]
    Normal,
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
    table = "incoming_ps_nx_position_dooot",
    queue = "ps_nx_position_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxPosition")]
pub struct PSNxPositionDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub collateral_mint: String,
    #[topic]
    pub borrow_mint: String,
    #[topic]
    pub leverage_mint: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub collateral_note: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub collateral_tokens: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_note: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_tokens: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_note: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_tokens: Decimal,
    /// u64 (0 - healthy, not liquidatable; 1 - unhealthy, liquidatable)
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub liquidation_flag: Decimal,
    /// u64 (The leverage ratio of the current position)
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_multiples: Decimal,
    pub position_type: PositionType,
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
    table = "incoming_ps_nx_margin_pool_dooot",
    queue = "ps_nx_margin_pool_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxMarginPool")]
pub struct PSNxMarginPoolDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub leveragefi: String,
    pub vault: String,
    pub fee_destination: String,
    pub pool_authority: String,
    #[topic]
    pub token_mint: String,
    pub token_price_oracle: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrowed_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_tokens: Decimal,
    /// The total amount of notes issued to depositors of tokens
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_notes: Decimal,

    /// The total amount of notes issued to borrowers of tokens
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub loan_notes: Decimal,
    /// Amount of unpaid interest to depositors, for deposit note exchange rate calculation
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_interest: Decimal,
    /// Amount of unrepaid interest by borrowers, for loan note exchange rate calculation
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub loan_interest: Decimal,
    /// 10% of interest goes to the protocol
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub protocol_fee: Decimal,
    /// The time the interest was last accrued up to
    #[ts(type = "number")]
    pub accrued_until: i64,
    /// If the utilization rate is flagged as full
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub utilization_flag: Decimal,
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
    table = "incoming_ps_nx_margin_account_dooot",
    queue = "ps_nx_margin_account_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxMarginAccount")]
pub struct PSNxMarginAccountDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub leveragefi: String,
    pub owner: String,
    pub deposits: Vec<CollateralDetail>,
    pub loans: Vec<LoanDetail>,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub jlp_notes: Decimal,
    pub active_loan: String,
    pub active_collateral: String,
    pub swap_temp: SwapTemp,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub account_type: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub liquidation_flag: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct CollateralDetail {
    pub token_mint: String,
    pub deposit_note: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub deposit_token: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub market_value: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct LoanDetail {
    pub token_mint: String,
    pub loan_note: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub loan_token: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct SwapTemp {
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub before_amount: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub expected: Decimal,
}
impl From<CollateralDetail> for ValueWrapper {
    fn from(value: CollateralDetail) -> Self {
        format!(
            "{}:{}:{}:{}",
            value.token_mint, value.deposit_note, value.deposit_token, value.market_value
        )
        .into()
    }
}
impl From<LoanDetail> for ValueWrapper {
    fn from(value: LoanDetail) -> Self {
        format!(
            "{}:{}:{}",
            value.token_mint, value.loan_note, value.loan_token
        )
        .into()
    }
}

impl From<SwapTemp> for ValueWrapper {
    fn from(value: SwapTemp) -> Self {
        format!("{}:{}", value.before_amount, value.expected).into()
    }
}
impl From<VSolPositionDetail> for ValueWrapper {
    fn from(value: VSolPositionDetail) -> Self {
        format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            value.collateral_mint,
            value.borrow_mint,
            value.leverage_mint,
            value.collateral_note,
            value.collateral_tokens,
            value.borrow_note,
            value.borrow_tokens,
            value.leverage_note,
            value.leverage_tokens,
            value.leverage_multiples,
            value.last_points_and_leverage_notes_rate,
            value.point_reward,
        )
        .into()
    }
}

impl From<InterestRateData> for ValueWrapper {
    fn from(value: InterestRateData) -> Self {
        format!(
            "{}:{}:{}",
            value.utilization_rate, value.k_value, value.b_value
        )
        .into()
    }
}

impl From<PositionType> for ValueWrapper {
    fn from(value: PositionType) -> Self {
        format!("{:?}", value).into()
    }
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    TS,
    ClickhouseDooot,
    Dooot,
    clickhouse::Row,
)]
#[clickhouse(
    table = "incoming_ps_nx_vsol_position_dooot",
    queue = "ps_nx_vsol_position_dooot",
    flush_ms = 2000
)]
#[dooot(name = "PSNxVSolPosition")]
pub struct PSNxVSolPositionDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub nx_market: String,
    pub owner: String,
    pub positions: Vec<VSolPositionDetail>,
    pub swap_temp: SwapTemp,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct InterestRateData {
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub utilization_rate: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub k_value: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub b_value: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct VSolPositionDetail {
    pub collateral_mint: String,
    pub borrow_mint: String,
    pub leverage_mint: String,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub collateral_note: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub collateral_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_note: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub borrow_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_note: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_tokens: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub leverage_multiples: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub last_points_and_leverage_notes_rate: Decimal,
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub point_reward: Decimal,
}
