use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Dooot, TS)]
#[dooot(name = "TokenPriceGlobal")]
pub struct TokenPriceGlobalDooot {
    pub time: NaiveDateTime,
    pub mint: String,
    pub quote_mint: String,
    #[ts(type = "number")]
    pub price_against_quote: Decimal,
}
