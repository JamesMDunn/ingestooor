use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

use super::OrderBookSchemaEntry;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_open_order")]
#[schema(name = "OpenOrder", proc = "indexer.fn_insert_time_open_order")]
pub struct OpenOrderUStateSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    // ideally make this owner - user wallet
    #[topic]
    pub owner: String,
    // ideally make this the account pub key of the open order
    #[topic]
    pub account: String,
    #[topic]
    pub market: String,
    pub bids: Vec<OrderBookSchemaEntry>,
    pub asks: Vec<OrderBookSchemaEntry>,
    #[topic]
    pub base_mint: String,
    #[topic]
    pub quote_mint: String,
}
