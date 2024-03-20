use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_mint_underlyings")]
pub struct MintUnderlyingSchema {
    pub time: NaiveDateTime,
    pub mint_pubkey: String,
    pub platform_program_pubkey: String,
    pub mints: Vec<String>,
    pub mints_qty_per_one_parent: Vec<f64>,
    pub total_underlying_amounts: Vec<Decimal>,
}

impl super::SchemaTrait for MintUnderlyingSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_mint_underlyings"
    }
    fn get_schema_name(&self) -> &'static str {
        "MintUnderlyings"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "MintUnderlyings.mint_pubkey.".to_string() + &self.mint_pubkey,
            "MintUnderlyings.platform_program_pubkey.".to_string() + &self.platform_program_pubkey,
        ]
    }
}
