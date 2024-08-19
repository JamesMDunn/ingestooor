use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_global_order_book")]
#[schema(name = "OrderBook", proc = "indexer.fn_insert_time_global_order_book")]
pub struct OrderBookGStateSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    #[topic]
    pub market: String,
    // Vec of [price, qty]
    pub bids: Vec<OrderBookSchemaEntry>,
    // Vec of [price, qty]
    pub asks: Vec<OrderBookSchemaEntry>,
    #[topic]
    pub base_mint: String,
    #[topic]
    pub quote_mint: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
#[postgres(name = "type_time_global_order_book_entry")]
pub struct OrderBookSchemaEntry {
    #[ts(type = "number")]
    pub price: Decimal,
    #[ts(type = "number")]
    pub quantity: Decimal,
}

impl From<OrderBookSchemaEntry> for ValueWrapper {
    fn from(entry: OrderBookSchemaEntry) -> Self {
        let price_value = entry.price.to_string().parse::<f64>().unwrap();
        let quantity_value = entry.quantity.to_string().parse::<f64>().unwrap();
        ValueWrapper::from(vec![price_value, quantity_value])
    }
}
