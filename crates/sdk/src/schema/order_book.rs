use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_order_book")]
#[schema(name = "OrderBook", proc = "indexer.fn_insert_time_order_book")]
pub struct OrderBookGStateSchema {
    pub time: NaiveDateTime,
    pub program_id: i32,
    pub market: String,
    // Vec of [price, qty]
    pub bids: Vec<OrderBookSchemaEntry>,
    // Vec of [price, qty]
    pub asks: Vec<OrderBookSchemaEntry>,
    pub base_mint: String,
    pub quote_mint: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_order_book_entry")]
pub struct OrderBookSchemaEntry {
    pub price: Decimal,
    pub quantity: Decimal,
}
