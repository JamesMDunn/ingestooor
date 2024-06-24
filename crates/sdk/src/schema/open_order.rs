use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

use super::OrderBookSchemaEntry;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[schema(name = "OpenOrder", proc = "indexer.fn_insert_time_clob_fill")]
pub struct OpenOrderUStateSchema {
    pub time: NaiveDateTime,
    pub program_id: i32,
    // ideally make this owner - user wallet
    pub owner: String,
    // ideally make this the account pub key of the open order
    pub account: String,
    pub market: String,
    pub is_bid: bool,
    pub orders: Vec<OrderBookSchemaEntry>,
}
