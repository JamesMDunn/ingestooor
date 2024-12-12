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
#[postgres(name = "type_global_lending_state")]
#[dooot(
    name = "LendingGState",
    proc = "indexer.fn_insert_time_global_lending_state"
)]
#[clickhouse(
    table = "time_global_lending_state",
    queue = "global_lending_state",
    flush_ms = 5000
)]
pub struct LendingGStateDooot {
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    #[ts(type = "number")]
    pub total_deposits: Decimal,
    #[ts(type = "number")]
    pub total_borrows: Decimal,
    pub supply_apr: f64,
    pub borrow_apr: f64,
    #[ts(type = "number")]
    pub supply_value_ratio: Option<Decimal>,
    #[ts(type = "number")]
    pub borrow_value_ratio: Option<Decimal>,
    pub pool_pubkey: Option<String>,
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
#[postgres(name = "type_user_lending_state")]
#[dooot(
    name = "LendingUState",
    proc = "indexer.fn_insert_time_user_lending_state"
)]
#[clickhouse(
    table = "time_user_lending_state",
    queue = "user_lending_state",
    flush_ms = 2000
)]
pub struct LendingUStateDooot {
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    #[topic]
    pub user_pubkey: String,
    #[ts(type = "number")]
    pub deposits: Decimal,
    #[ts(type = "number")]
    pub borrows: Decimal,
    #[ts(type = "number")]
    pub deposit_shares: Option<Decimal>,
    #[ts(type = "number")]
    pub borrow_shares: Option<Decimal>,
    pub pool_pubkey: Option<String>,
}
