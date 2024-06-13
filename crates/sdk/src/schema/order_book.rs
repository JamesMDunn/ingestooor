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
    // Vec of [price, qty]
    pub bids: Vec<Vec<f64>>,
    // Vec of [price, qty]
    pub asks: Vec<Vec<f64>>,
}
