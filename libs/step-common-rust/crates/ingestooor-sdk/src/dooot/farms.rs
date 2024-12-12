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
#[clickhouse(table = "lookup_farm_info", queue = "farm_info", flush_ms = 5000)]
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
#[dooot(name = "GFarmState", proc = "indexer.fn_insert_time_global_farm_state")]
#[clickhouse(
    table = "time_global_farm_state",
    queue = "global_farm_state",
    flush_ms = 5000
)]
pub struct GFarmStateDooot {
    pub time: NaiveDateTime,
    #[ts(type = "number")]
    pub last_updated_slot: Option<Decimal>,
    pub farm_pubkey: String,
    #[ts(type = "number[]")]
    pub reward_rates: Vec<Decimal>,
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
#[dooot(name = "UFarmState", proc = "indexer.fn_insert_time_user_farm_state")]
#[clickhouse(
    table = "time_user_farm_state",
    queue = "user_farm_state",
    flush_ms = 2000
)]
pub struct UFarmStateDooot {
    pub time: NaiveDateTime,
    #[ts(type = "number")]
    pub last_updated_slot: Option<Decimal>,
    pub farm_pubkey: String,
    pub user_pubkey: String,
    #[ts(type = "number[]")]
    pub token_deposits: Vec<Decimal>,
    #[ts(type = "number[]")]
    pub reward_tokens_pending: Vec<Decimal>,
    #[ts(type = "number[]")]
    pub reward_tokens_complete: Vec<Decimal>,
}
