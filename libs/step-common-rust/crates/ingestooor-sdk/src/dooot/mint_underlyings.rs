use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// This dooot representschanges to a mints underlying assets.  This could
/// be a LP token, a yield bearing token, or other derivatives supported.
/// The topic prefix is `MintUnderlyings`.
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
#[postgres(name = "type_time_mint_underlyings")]
#[dooot(
    name = "MintUnderlyingsGlobal",
    proc = "indexer.fn_insert_time_mint_underlyings"
)]
#[clickhouse(
    table = "incoming_mint_underlyings_global_dooot",
    queue = "mint_underlyings_global_dooot",
    flush_ms = 5000
)]
pub struct MintUnderlyingsGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub platform_program_pubkey: String,
    pub mints: Vec<String>,
    #[ts(type = "Array<number>")]
    pub mints_qty_per_one_parent: Vec<f64>,
    /// u64s
    #[ts(type = "Array<number>")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_vec_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_vec_u64"
    )]
    pub total_underlying_amounts: Vec<Decimal>,
    /// What discriminates this datapoint from others,
    /// i.e., two SOL/USDC pools on the same program id, in this case use pool_id
    pub discriminant_id: String,
}
