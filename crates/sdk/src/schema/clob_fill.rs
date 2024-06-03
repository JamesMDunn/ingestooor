use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema represents a central limit order book fill.
/// The topic prefix is `ClobFill`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_clob_fill")]
#[schema(name = "ClobFill", proc = "indexer.fn_insert_time_clob_fill")]
pub struct ClobFillSchema {
    pub time: NaiveDateTime,
    //TODO: THIS NEEDS TO BE A STRING AND EXPOSED AS A TOPIC
    pub program_id: i32,
    /// This field is exposed as a topic
    #[topic]
    pub market_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub base_mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub quote_mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub taker_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub maker_pubkey: String,
    pub buy_side: bool,
    pub base_qty: f64,
    pub price: f64,
    pub taker_fee: f64,
    pub maker_fee: f64,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub referrer_pubkey: Option<String>,
    pub referral_fee: f64,
}
