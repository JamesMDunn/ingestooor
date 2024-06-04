use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;


#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_clob_fill")]
#[schema(name = "ClobBook", proc = "indexer.fn_insert_time_clob_fill")]
pub struct ClobBookSchema {
    pub time: NaiveDateTime,
    // keep base mint, quotemint? stuff already tied to clobfills?
    pub pubkey: String,
    pub bids_pubkey: String,
    pub asks_pubkey: String,
    // amount of bids
    pub bids_qty: u32,
    // amount of asks
    pub asks_qty: u32,
    // mints
    pub base_mint: String,
    pub quote_mint: String,
    // vaults
    pub base_vault: String,
    pub quote_vault: String,
    // vault amounts
    pub base_qty: Decimal,
    pub quote_qty: Decimal,

    // keep?
    // pub fees_accrued: Decimal,
    // pub fees_to_referrers: Decimal,
    // 
    // pub referrer_rebates_accrued: Decimal,
    // pub fees_available: Decimal,
    //
    // pub maker_fee: Decimal,
    // pub taker_fee: Decimal,
    // 
    //
    // pub maker_volume: Decimal,
    // pub taker_volume: Decimal
}  
