use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_global_lending_state")]
#[schema(
    name = "LendingGState",
    proc = "indexer.fn_insert_time_global_lending_state"
)]
pub struct LendingGStateSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    #[ts(type = "number")]
    pub total_deposits: Decimal,
    #[ts(type = "number")]
    pub total_borrows: Decimal,
    /// A tracking value that should increase over time, similar to xSTEP/STEP ratio.
    /// Taking (new_ratio - old_ratio) / old_ratio should give a percentage increase in value, aka APR.
    ///
    /// If this is not directly tracked in account state, it should be derived from other values. Protocol dependent.
    pub deposits_value_ratio: f64,
    /// A tracking value that should increase over time, similar to xSTEP/STEP ratio.
    /// Taking (new_ratio - old_ratio) / old_ratio should give a percentage increase in value, aka APR.
    ///
    /// If this is not directly tracked in account state, it should be derived from other values. Protocol dependent.
    pub borrows_value_ratio: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_user_lending_state")]
#[schema(
    name = "LendingUState",
    proc = "indexer.fn_insert_time_user_lending_state"
)]
pub struct LendingUStateSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub mint: String,
    #[topic]
    pub platform_program_pubkey: String,
    #[topic]
    pub user_pubkey: String,
    #[ts(type = "number")]
    pub deposits: Decimal,
    #[ts(type = "number")]
    pub borrows: Decimal,
}
