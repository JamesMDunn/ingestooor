use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema represents an Orca Liquidity changes.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_pool_liquidity_changes")]
#[schema(
    name = "Liquidity",
    proc = "indexer.fn_insert_time_pool_liquidity_change"
)]
pub struct LiquidityChangeEventSchema {
    pub time: NaiveDateTime,
    pub owner: String,
    pub pool: String,
    pub mint: Vec<String>,
    #[ts(type = "number")]
    pub amount: Vec<Decimal>,
}
