use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// Same as LP one, but may diverge in future
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct FarmInfoUnderlyingMintVault {
    pub mint: String,
    pub vault: String,
}

impl From<FarmInfoUnderlyingMintVault> for ValueWrapper {
    fn from(value: FarmInfoUnderlyingMintVault) -> Self {
        format!("{}:{}", value.mint, value.vault).into()
    }
}

/// lookup_farm_info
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
#[postgres(name = "type_farm_info")]
#[dooot(name = "FarmInfo", proc = "indexer.fn_insert_lookup_farm_info")]
#[clickhouse(
    table = "incoming_lookup_farm_info_dooot",
    queue = "lookup_farm_info_dooot",
    flush_ms = 5000
)]
pub struct FarmInfoDooot {
    pub farm_pubkey: String,
    pub program_pubkey: String,
    pub deposit_token_vaults: Vec<FarmInfoUnderlyingMintVault>,
    pub reward_token_vaults: Vec<FarmInfoUnderlyingMintVault>,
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
#[postgres(name = "type_global_farm_state")]
#[dooot(name = "FarmGlobal", proc = "indexer.fn_insert_time_global_farm_state")]
#[clickhouse(
    table = "incoming_farm_global_dooot",
    queue = "farm_global_dooot",
    flush_ms = 5000
)]
pub struct FarmGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// u64
    #[ts(type = "number", optional)]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64_opt",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64_opt"
    )]
    pub last_updated_slot: Option<Decimal>,
    #[topic]
    pub farm_pubkey: String,
    /// u64s
    #[ts(type = "number[]")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_vec_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_vec_u64"
    )]
    pub reward_rates: Vec<Decimal>,
    /// u128s
    #[ts(type = "number[]")]
    pub reward_tokens_per_token_stored: Vec<String>,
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
#[postgres(name = "type_user_farm_state")]
#[dooot(name = "FarmUser", proc = "indexer.fn_insert_time_user_farm_state")]
#[clickhouse(
    table = "incoming_farm_user_dooot",
    queue = "farm_user_dooot",
    flush_ms = 2000
)]
pub struct FarmUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// u64
    #[ts(type = "number", optional)]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_u64_opt",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_u64_opt"
    )]
    pub last_updated_slot: Option<Decimal>,
    #[topic]
    pub farm_pubkey: String,
    #[topic]
    pub user_pubkey: String,
    /// u64s
    #[ts(type = "number[]")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_vec_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_vec_u64"
    )]
    pub token_deposits: Vec<Decimal>,
    /// u64s
    #[ts(type = "number[]")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_vec_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_vec_u64"
    )]
    pub reward_tokens_pending: Vec<Decimal>,
    /// u64s
    #[ts(type = "number[]")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_vec_u64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_vec_u64"
    )]
    pub reward_tokens_complete: Vec<Decimal>,
}
