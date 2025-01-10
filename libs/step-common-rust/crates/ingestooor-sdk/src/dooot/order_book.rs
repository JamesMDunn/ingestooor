use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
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
#[postgres(name = "type_time_global_order_book")]
#[dooot(
    name = "ClobOrderBookGlobal",
    proc = "indexer.fn_insert_time_global_order_book"
)]
#[clickhouse(
    table = "incoming_clob_order_book_global_dooot",
    queue = "clob_order_book_global_dooot",
    flush_ms = 5000
)]
pub struct ClobOrderBookGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    #[topic]
    pub market: String,
    // Vec of [price, qty]
    pub bids: Vec<OrderBookDoootEntry>,
    // Vec of [price, qty]
    pub asks: Vec<OrderBookDoootEntry>,
    #[topic]
    pub base_mint: String,
    #[topic]
    pub quote_mint: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
#[postgres(name = "type_time_global_order_book_entry")]
pub struct OrderBookDoootEntry {
    /// Decimal
    #[ts(type = "number")]
    pub price: Decimal,
    /// Float64
    #[ts(type = "number")]
    #[serde(
        serialize_with = "crate::serde::ch_decimal::serialize_ch_decimal_f64",
        deserialize_with = "crate::serde::ch_decimal::deserialize_ch_decimal_f64"
    )]
    pub quantity: Decimal,
}

#[allow(clippy::unwrap_used)]
impl From<OrderBookDoootEntry> for ValueWrapper {
    fn from(entry: OrderBookDoootEntry) -> Self {
        let price_value = entry.price.to_string().parse::<f64>().unwrap();
        let quantity_value = entry.quantity.to_string().parse::<f64>().unwrap();
        ValueWrapper::from(vec![price_value, quantity_value])
    }
}
