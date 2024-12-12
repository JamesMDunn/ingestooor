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
#[postgres(name = "type_time_user_open_order")]
#[dooot(name = "OpenOrder", proc = "indexer.fn_insert_time_user_open_order")]
#[clickhouse(table = "time_user_open_order", queue = "open_order", flush_ms = 2000)]
pub struct OpenOrderUStateDooot {
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    #[topic]
    pub market: String,
    // pubkey of the open order
    #[topic]
    pub account: String,
    //owner = user wallet
    #[topic]
    pub owner: String,
    // a u128 stringified
    pub order_id: String,
    pub is_buy: bool,
    #[ts(type = "number")]
    pub price: Decimal,
    #[ts(type = "number")]
    pub unfilled_qty: Decimal,
    #[topic]
    pub base_mint: String,
    #[topic]
    pub quote_mint: String,
}
