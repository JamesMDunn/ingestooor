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
#[dooot(name = "OraclePriceEvent")]
#[clickhouse(
    table = "incoming_oracle_price_event_dooot",
    queue = "oracle_price_event_dooot",
    flush_ms = 2000
)]
pub struct OraclePriceEventDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// Decimal
    #[ts(type = "number")]
    pub price: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64_opt",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64_opt"
    )]
    pub confidence: Option<Decimal>,
    pub feed_account_pubkey: String,
}
