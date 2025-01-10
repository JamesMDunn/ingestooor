use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// This dooot represents a swap. Swaps can be nested, so the parent_amm_program_pubkey
/// is used to track the parent swap.
/// The topic prefix is `Swap`.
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
#[postgres(name = "type_time_swap")]
#[dooot(name = "SwapEvent", proc = "indexer.fn_insert_time_token_swaps")]
#[clickhouse(
    table = "incoming_swap_event_dooot",
    queue = "swap_event_dooot",
    flush_ms = 5000
)]
pub struct SwapEventDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub program_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub swap_auth_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub in_mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub out_mint_pubkey: String,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub in_amount: Decimal,
    /// u64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64"
    )]
    pub out_amount: Decimal,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub referring_platform_account_pubkey: Option<String>,
    /// u64
    #[ts(type = "number", optional)]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64_opt",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64_opt"
    )]
    pub platform_referral_fee: Option<Decimal>,
    #[ts(optional)]
    pub parent_amm_program_pubkey: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub market_pubkey: Option<String>,
}
