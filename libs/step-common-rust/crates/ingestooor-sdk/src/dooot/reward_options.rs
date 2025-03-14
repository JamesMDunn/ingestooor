use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// CallOptionDistributorDooot dooot for tracking call options written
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
#[dooot(name = "CallOptionDistributor")]
#[clickhouse(
    table = "incoming_call_option_distributor_dooot",
    queue = "call_option_distributor_dooot",
    flush_ms = 5000
)]
pub struct CallOptionDistributorDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,

    /// The writer
    pub writer: String,

    /// The index of the distributor
    pub index: u16,

    /// Reference to the distributor
    pub distributor_pubkey: String,
    
    /// Base mint pubkey
    pub base_mint: String,
    
    /// Quote mint pubkey
    pub quote_mint: String,
    
    /// Strike price of the call option (in smallest units of the price mint)
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub strike_price: Decimal,
    
    /// Expiry datetime of the call option
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub expires_on: NaiveDateTime,

    // The total amount written
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub written_amount: Decimal,

    /// The number of users written for
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub users_written_for: Decimal,
}

/// CallOptionExerciseEventDooot dooot for tracking call option exercises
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
#[dooot(name = "CallOptionExerciseEvent")]
#[clickhouse(
    table = "incoming_call_option_exercise_event_dooot",
    queue = "call_option_exercise_event_dooot",
    flush_ms = 5000
)]
pub struct CallOptionExerciseEventDooot {
    /// The distributor
    pub distributor: String,

    /// The user exercising the call option
    pub user: String,

    /// The amount exercised
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub reward_amount_exercised: Decimal,
}