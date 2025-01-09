use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde::Serialize;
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
#[postgres(name = "type_global_clmm_state")]
#[dooot(name = "GlobalCLMMState", proc = "indexer.fn_insert_global_clmm_state")]
#[clickhouse(
    table = "incoming_clmm_global_dooot",
    queue = "clmm_global_dooot",
    flush_ms = 5000
)]
pub struct ClmmGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    pub total_liquidity_shares: Option<String>,
    #[ts(type = "number")]
    pub current_price: Decimal,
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
#[postgres(name = "type_user_clmm_state")]
#[dooot(name = "UserCLMMState", proc = "indexer.fn_insert_user_clmm_state")]
#[clickhouse(
    table = "incoming_clmm_user_dooot",
    queue = "clmm_user_dooot",
    flush_ms = 2000
)]
pub struct ClmmUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    pub user_pubkey: String,
    pub position_mint: Option<String>,
    #[ts(type = "number")]
    pub upper_price: Decimal,
    #[ts(type = "number")]
    pub lower_price: Decimal,
    pub liquidity_shares: String,
}
