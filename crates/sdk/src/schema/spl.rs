use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_sol_transfer")]
pub struct SolTransferSchema {
    pub time: NaiveDateTime,
    pub source_pubkey: String,
    pub destination_pubkey: String,
    pub amount: i64,
    pub parent_program: Option<String>,
}

impl super::SchemaTrait for SolTransferSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_sol_transfer"
    }
    fn get_schema_name(&self) -> &'static str {
        "SolTransfer"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "SolTransfer.source_pubkey.".to_string() + &self.source_pubkey,
            "SolTransfer.destination_pubkey.".to_string() + &self.destination_pubkey,
        ]
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_token_transfer")]
pub struct SplTransferSchema {
    pub time: NaiveDateTime,
    pub source_pubkey: Option<String>,
    pub destination_pubkey: Option<String>,
    pub mint_pubkey: String,
    pub amount: Decimal,
    pub parent_program: Option<String>,
    pub spl_version: i16,
    pub tx_id: String,
}

impl super::SchemaTrait for SplTransferSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_token_transfer"
    }
    fn get_schema_name(&self) -> &'static str {
        "SplTransfer"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "SplTransfer.source_pubkey.".to_string()
                + &self.source_pubkey.as_ref().unwrap_or(&"".to_string()),
            "SplTransfer.destination_pubkey.".to_string()
                + &self.destination_pubkey.as_ref().unwrap_or(&"".to_string()),
            "SplTransfer.mint_pubkey.".to_string() + &self.mint_pubkey,
        ]
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_token_balance")]
pub struct SplTokenBalanceSchema {
    pub time: NaiveDateTime,
    pub owner_pubkey: String,
    pub token_account_pubkey: String,
    pub mint_pubkey: String,
    pub balance: Decimal,
}

impl super::SchemaTrait for SplTokenBalanceSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_token_balance"
    }
    fn get_schema_name(&self) -> &'static str {
        "SplTokenBalance"
    }
    fn get_topics(&self) -> Vec<String> {
        vec![
            "SplTokenBalance.owner_pubkey.".to_string() + &self.owner_pubkey,
            "SplTokenBalance.token_account_pubkey.".to_string() + &self.token_account_pubkey,
            "SplTokenBalance.mint_pubkey.".to_string() + &self.mint_pubkey,
        ]
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_mint_supply_data")]
pub struct SupplySchema {
    pub block_time: NaiveDateTime,
    pub mint: String,
    pub total_supply: Decimal,
    pub circulating_supply: Option<Decimal>,
    pub spl_version: i16,
}

impl super::SchemaTrait for SupplySchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_mint_supply"
    }
    fn get_schema_name(&self) -> &'static str {
        "Supply"
    }
    fn get_topics(&self) -> Vec<String> {
        vec!["Supply.mint.".to_string() + &self.mint]
    }
}
