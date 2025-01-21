use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, Default, Dooot, TS)]
#[dooot(name = "OraclePriceEvent")]
pub struct OraclePriceEventDooot {
    pub time: NaiveDateTime,
    #[ts(type = "number")]
    pub price: Decimal,
    pub confidence: Option<u64>,
    pub feed_account_pubkey: String,
    pub feed_id: String,
    pub mint: Option<String>,
}
