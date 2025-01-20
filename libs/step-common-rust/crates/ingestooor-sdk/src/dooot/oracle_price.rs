use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Dooot, TS)]
#[dooot(name = "OraclePriceEvent")]
pub struct OraclePriceEventDooot {
    pub time: NaiveDateTime,
    #[ts(type = "number")]
    pub price: Decimal,
    #[ts(type = "number")]
    pub confidence: Option<Decimal>,
    pub feed_account_pubkey: String,
}
