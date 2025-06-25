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
#[postgres(name = "type_time_user_open_order")]
#[dooot(name = "ClobUser", proc = "indexer.fn_insert_time_user_open_order")]
#[clickhouse(
    table = "incoming_clob_user_dooot",
    queue = "clob_user_dooot",
    flush_ms = 2000
)]
pub struct ClobUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    #[topic]
    pub market: String,
    // pubkey of the open order
    #[topic]
    pub account: String,
    //owner = user wallet
    #[topic]
    pub owner: String,
    // Actual String
    pub order_id: String,
    pub is_buy: bool,
    /// Decimal
    #[ts(type = "number")]
    pub price: Decimal,
    /// Float64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_f64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_f64"
    )]
    pub unfilled_qty: Decimal,
    #[topic]
    pub base_mint: String,
    #[topic]
    pub quote_mint: String,
    //todooptional expiration date naivedatetime // also add nullable datetime64-regula to the clickhouse, 
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub expiry_time: NaiveDateTime,
}
