use postgres_types::ToSql;
use serde::{Deserialize, Serialize};

use super::SchemaTrait;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default)]
#[postgres(name = "type_time_slot_stats")]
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
    pub info: Option<String>,
}

impl SchemaTrait for SlotStatsSchema {
    fn get_proc_name(&self) -> &'static str {
        "indexer.fn_insert_time_slot_stats"
    }
    fn get_schema_name(&self) -> &'static str {
        "SlotStats"
    }
    fn get_topics(&self) -> Vec<String> {
        vec!["SlotStats".to_string()]
    }
}
