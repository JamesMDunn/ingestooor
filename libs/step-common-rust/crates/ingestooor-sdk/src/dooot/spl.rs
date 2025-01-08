use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// This dooot represents a Solana transfer.
/// The topic prefix is `SolTransfer`.
#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[postgres(name = "type_time_sol_transfer")]
#[dooot(name = "SolTransfer", proc = "indexer.fn_insert_time_sol_transfer")]
#[clickhouse(table = "reader_sol_transfer", queue = "sol_transfer", flush_ms = 5000)]
pub struct SolTransferDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub source_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub destination_pubkey: String,
    pub amount: i64,
    #[ts(optional)]
    pub parent_program: Option<String>,
}

/// This dooot represents a Solana token transfer.
/// The topic prefix is `SplTransfer`.
#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[postgres(name = "type_time_token_transfer")]
#[dooot(name = "SplTransfer", proc = "indexer.fn_insert_time_token_transfer")]
#[clickhouse(table = "time_spl_transfer", queue = "spl_transfer", flush_ms = 5000)]
pub struct SplTransferDooot {
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub source_pubkey: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub destination_pubkey: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    pub mint_pubkey: String,
    #[ts(type = "number")]
    pub amount: Decimal,
    #[ts(optional)]
    pub parent_program: Option<String>,
    pub spl_version: i16,
    pub tx_id: String,
}

/// This dooot represents a Solana token account balance change.
/// The topic prefix is `SplTokenBalance`.
#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[postgres(name = "type_time_token_balance")]
#[dooot(
    name = "SplTokenBalance",
    proc = "indexer.fn_insert_time_token_balance"
)]
#[clickhouse(table = "time_token_balance", queue = "token_balance", flush_ms = 2000)]
pub struct SplTokenBalanceDooot {
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub owner_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub token_account_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub mint_pubkey: String,
    #[ts(type = "number")]
    pub balance: Decimal,
    pub spl_version: i16,
}

/// This dooot represents a Solana mint supply change.
/// The topic prefix is `SplTokenSupply`.
#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    ToSql,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[postgres(name = "type_mint_supply_data")]
#[dooot(name = "Supply", proc = "indexer.fn_insert_time_mint_supply")]
#[clickhouse(table = "time_mint_supply", queue = "mint_supply", flush_ms = 1000)]
pub struct SupplyDooot {
    pub block_time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub mint: String,
    #[ts(type = "number")]
    pub total_supply: Decimal,
    #[ts(type = "number", optional)]
    pub circulating_supply: Option<Decimal>,
    pub spl_version: i16,
}
