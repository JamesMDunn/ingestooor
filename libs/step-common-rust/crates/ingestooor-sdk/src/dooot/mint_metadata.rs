use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

/// This dooot represents mint metadata being created or updated.
/// The topic prefix is `MintMetadata`.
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
#[postgres(name = "type_lookup_mint_metadata")]
#[dooot(name = "MintMetadata", proc = "indexer.fn_update_mint_metadata")]
#[clickhouse(
    table = "lookup_mint_metadata",
    queue = "mint_metadata",
    flush_ms = 2000
)]
pub struct MintMetadataDooot {
    /// This field is exposed as a topic
    #[topic]
    pub mint: String,
    #[ts(optional)]
    pub symbol: Option<String>,
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub description: Option<String>,
    #[ts(optional)]
    pub logouri: Option<String>,
    #[ts(optional)]
    pub token_standard: Option<i16>,
    #[ts(optional)]
    pub decimals: Option<i16>,
    #[ts(optional)]
    pub spl_version: Option<i16>,
    #[ts(optional)]
    pub mint_authority: Option<String>,
    #[ts(optional)]
    pub metadata_uri: Option<String>,
    #[ts(optional)]
    pub metadata_fetch_success: Option<NaiveDateTime>,
}
