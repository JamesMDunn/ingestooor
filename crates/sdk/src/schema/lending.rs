// use chrono::NaiveDateTime;
// use postgres_types::ToSql;
// use rust_decimal::Decimal;
// use serde::{Deserialize, Serialize};
// use step_ingestooor_derive::Schema;

// #[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
// #[postgres(name = "type_global_lending_state")] // stand-in for now
// #[schema(
//   name = "GLendingState",
//   proc = "indexer.fn_upsert_global_lending_state"
// )]
// pub struct GLendingState {
//   pub time: NaiveDateTime,
//   #[topic]
//   pub mint: String,
//   #[topic]
//   pub platform_program_pubkey: String,
//   pub total_deposits: Decimal,
//   pub total_borrows: Decimal,
// }

// #[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
// #[postgres(name = "type_user_lending_state")] // stand-in for now
// #[schema(
//   name = "ULendingState",
//   proc = "indexer.fn_upsert_lending_state"
// )]
// pub struct ULendingState {
//   pub time: NaiveDateTime,
//   #[topic]
//   pub user: String,
//   #[topic]
//   pub mint: String,
//   pub deposits: Decimal,
//   pub borrows: Decimal,
//   pub withdrawable: Decimal, // Should this be "accrued interest"?
//   pub owed: Decimal,
// }