use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]

#[schema(name = "OrderBook", proc = "indexer.fn_insert_time_clob_fill")]
pub struct OrderBookGStateSchema {
    pub time: NaiveDateTime,
    pub market: String,
    // TODO fix to tuples, setting this for now to compile and parse ix's
    pub bids: Vec<f64>,
    pub asks: Vec<f64>,
}
