use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_token_swaps")]
pub struct SwapSchema {
    pub time: NaiveDateTime,
    pub program_pubkey: String,
    pub swap_auth_pubkey: String,
    pub in_mint_pubkey: String,
    pub out_mint_pubkey: String,
    pub in_amount: Decimal,
    pub out_amount: Decimal,
    pub referring_platform_account_pubkey: Option<String>,
    pub platform_referral_fee: Option<Decimal>,
    pub parent_amm_program_pubkey: Option<String>,
}

impl super::SchemaTrait for SwapSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_token_swaps"
    }
    fn get_schema_name(&self) -> &'static str {
        "Swap"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "Swap.program_pubkey.".to_string() + &self.program_pubkey,
            "Swap.swap_auth_pubkey.".to_string() + &self.swap_auth_pubkey,
            "Swap.in_mint_pubkey.".to_string() + &self.in_mint_pubkey,
            "Swap.out_mint_pubkey.".to_string() + &self.out_mint_pubkey,
            "Swap.referring_platform_account_pubkey.".to_string()
                + &self
                    .referring_platform_account_pubkey
                    .as_ref()
                    .unwrap_or(&"".to_string()),
        ]
    }
}
