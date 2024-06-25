use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

use super::OrderBookSchemaEntry;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_open_order")]
#[schema(name = "OpenOrder", proc = "indexer.fn_insert_time_open_order")]
pub struct OpenOrderUStateSchema {
    pub time: NaiveDateTime,
    pub program_id: i32,
    // ideally make this owner - user wallet
    pub owner: String,
    // ideally make this the account pub key of the open order
    pub account: String,
    pub market: String,
    pub bids: Vec<OrderBookSchemaEntry>,
    pub asks: Vec<OrderBookSchemaEntry>,
    pub base_mint: String,
    pub quote_mint: String,
}
