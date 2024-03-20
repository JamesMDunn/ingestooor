use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_clob_fill")]
pub struct ClobFillSchema {
    pub time: NaiveDateTime,
    /// TODO: THIS NEEDS TO BE A STRING
    pub program_id: i32,
    pub market_pubkey: String,
    pub base_mint_pubkey: String,
    pub quote_mint_pubkey: String,
    pub taker_pubkey: String,
    pub maker_pubkey: String,
    pub buy_side: bool,
    pub base_qty: f64,
    pub price: f64,
    pub taker_fee: f64,
    pub maker_fee: f64,
    pub referrer_pubkey: Option<String>,
    pub referral_fee: f64,
}

impl super::SchemaTrait for ClobFillSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_clob_fill"
    }
    fn get_schema_name(&self) -> &'static str {
        "ClobFill"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "ClobFill.market_pubkey.".to_string() + &self.market_pubkey,
            "ClobFill.base_mint_pubkey.".to_string() + &self.base_mint_pubkey,
            "ClobFill.quote_mint_pubkey.".to_string() + &self.quote_mint_pubkey,
            "ClobFill.taker_pubkey.".to_string() + &self.taker_pubkey,
            "ClobFill.maker_pubkey.".to_string() + &self.maker_pubkey,
        ]
    }
}
