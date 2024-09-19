use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema represents mint metadata being created or updated.
/// The topic prefix is `MintMetadata`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_lookup_mint_metadata")]
#[schema(name = "MintMetadata", proc = "indexer.fn_update_mint_metadata")]
pub struct MintMetadataSchema {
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
}
