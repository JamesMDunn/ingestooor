use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema representschanges to a mints underlying assets.  This could
/// be a LP token, a yield bearing token, or other derivatives supported.
/// The topic prefix is `MintUnderlyings`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_mint_underlyings")]
#[schema(
    name = "MintUnderlyings",
    proc = "indexer.fn_insert_time_mint_underlyings"
)]
pub struct MintUnderlyingSchema {
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub mint_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub platform_program_pubkey: String,
    pub mints: Vec<String>,
    #[ts(type = "Array<number>")]
    pub mints_qty_per_one_parent: Vec<f64>,
    #[ts(type = "Array<number>")]
    pub total_underlying_amounts: Vec<Decimal>,
}
