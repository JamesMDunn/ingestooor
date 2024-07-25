use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_token_balance")]
#[schema(
    name = "SolTokenBalance",
    proc = "indexer.fn_insert_time_token_balance"
)]
pub struct SolBalanceSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub owner_pubkey: String,
    #[ts(type = "number")]
    pub balance: Decimal,
}
