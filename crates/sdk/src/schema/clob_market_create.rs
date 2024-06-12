use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

/// This schema represents a central limit order book fill.
/// The topic prefix is `ClobFill`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_clob_fill")]
#[schema(name = "ClobMarketCreate", proc = "indexer.fn_insert_time_clob_fill")]
pub struct ClobMarketCreateEventSchema {
    pub created: NaiveDateTime,
    pub program_id: i32,
    pub market_pubkey: String,
    pub base_mint_pubkey: String,
    pub quote_mint_pubkey: String,
    pub base_vault: String,
    pub quote_vault: String,
    pub bids_acc: String,
    pub asks_acc: String,
}
