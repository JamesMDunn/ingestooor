use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema represents slot stats.
/// The topic prefix is `SlotStats`.
/// The schema is exposed as a general topic `SlotStats` and has no other field level topics.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_slot_stats")]
#[schema(name = "SlotStats", proc = "indexer.fn_insert_time_slot_stats", topic)]
pub struct SlotStatsSchema {
    pub time: chrono::NaiveDateTime,
    pub slot: i64,
    pub tx_success_count: i32,
    pub tx_success_fees: i64,
    pub tx_success_fees_priority: i64,
    pub tx_error_count: i32,
    pub tx_error_fees: i64,
    pub tx_error_fees_priority: i64,
    pub tx_vote_count: i32,
    pub tx_vote_fees: i64,
    pub tx_vote_error_count: i32,
    pub tx_vote_error_fees: i64,
    pub programs: Vec<String>,
    pub program_success_counts: Vec<i32>,
    pub program_error_counts: Vec<i32>,
    pub payers: Vec<String>,
    pub mints: Vec<String>,
    pub mint_new_account_counts: Vec<i32>,
    pub new_mints_fungible_count: i32,
    pub new_mints_nonfungible_count: i32,
    #[ts(optional)]
    pub info: Option<String>,
}
