use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_sol_transfer")]
#[schema(name = "SolTransfer", proc = "indexer.fn_insert_time_sol_transfer")]
pub struct SolTransferSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub source_pubkey: String,
    #[topic]
    pub destination_pubkey: String,
    pub amount: i64,
    pub parent_program: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_token_transfer")]
#[schema(name = "SplTransfer", proc = "indexer.fn_insert_time_token_transfer")]
pub struct SplTransferSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub source_pubkey: Option<String>,
    #[topic]
    pub destination_pubkey: Option<String>,
    #[topic]
    pub mint_pubkey: String,
    pub amount: Decimal,
    pub parent_program: Option<String>,
    pub spl_version: i16,
    pub tx_id: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_token_balance")]
#[schema(
    name = "SplTokenBalance",
    proc = "indexer.fn_insert_time_token_balance"
)]
pub struct SplTokenBalanceSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub owner_pubkey: String,
    #[topic]
    pub token_account_pubkey: String,
    #[topic]
    pub mint_pubkey: String,
    pub balance: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_mint_supply_data")]
#[schema(name = "Supply", proc = "indexer.fn_insert_time_mint_supply")]
pub struct SupplySchema {
    pub block_time: NaiveDateTime,
    #[topic]
    pub mint: String,
    pub total_supply: Decimal,
    pub circulating_supply: Option<Decimal>,
    pub spl_version: i16,
}
