use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// This dooot represents a central limit order book fill.
/// The topic prefix is `ClobFill`.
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
#[postgres(name = "type_time_clob_fill")]
#[dooot(name = "ClobFillGlobal", proc = "indexer.fn_insert_time_clob_fill")]
#[clickhouse(
    table = "incoming_clob_fill_global_dooot",
    queue = "clob_fill_global_dooot",
    flush_ms = 5000
)]
pub struct ClobFillGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub program_id: String,
    /// This field is exposed as a topic
    #[topic]
    pub market_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub base_mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub quote_mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub taker_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub maker_pubkey: String,
    pub buy_side: bool,
    pub base_qty: f64,
    pub price: f64,
    pub taker_fee: f64,
    pub maker_fee: f64,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub referrer_pubkey: Option<String>,
    pub referral_fee: f64,
}
