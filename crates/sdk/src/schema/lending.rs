use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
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
    pub total_deposits: Decimal,
    pub total_borrows: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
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
    pub deposits: Decimal,
    pub borrows: Decimal,
}
