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
#[dooot(name = "TokenPriceGlobal")]
#[clickhouse(
    table = "incoming_token_price_global_dooot",
    queue = "token_price_global_dooot",
    flush_ms = 2000
)]
pub struct TokenPriceGlobalDooot {
    pub time: NaiveDateTime,
    pub mint: String,
    pub quote_mint: String,
    #[ts(type = "number")]
    pub price_against_quote: Decimal,
}
