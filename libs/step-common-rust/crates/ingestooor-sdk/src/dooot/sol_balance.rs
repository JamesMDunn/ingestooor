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
#[postgres(name = "type_time_sol_balance")]
#[dooot(name = "SolBalance", proc = "indexer.fn_insert_time_sol_balance")]
#[clickhouse(table = "time_sol_balance", queue = "sol_balance", flush_ms = 2000)]
pub struct SolBalanceDooot {
    pub time: NaiveDateTime,
    #[topic]
    pub account_pubkey: String,
    #[ts(type = "number")]
    pub balance: Decimal,
}
