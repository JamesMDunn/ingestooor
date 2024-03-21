use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_clob_fill")]
#[schema(name = "ClobFill", proc = "indexer.fn_insert_time_clob_fill")]
pub struct ClobFillSchema {
    pub time: NaiveDateTime,
    /// TODO: THIS NEEDS TO BE A STRING
    pub program_id: i32,
    #[topic]
    pub market_pubkey: String,
    #[topic]
    pub base_mint_pubkey: String,
    #[topic]
    pub quote_mint_pubkey: String,
    #[topic]
    pub taker_pubkey: String,
    #[topic]
    pub maker_pubkey: String,
    pub buy_side: bool,
    pub base_qty: f64,
    pub price: f64,
    pub taker_fee: f64,
    pub maker_fee: f64,
    pub referrer_pubkey: Option<String>,
    pub referral_fee: f64,
}
