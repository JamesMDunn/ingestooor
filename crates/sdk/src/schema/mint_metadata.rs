use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_lookup_mint_metadata")]
#[schema(name = "MintMetadata", proc = "indexer.fn_update_mint_metadata")]
pub struct MintMetadataSchema {
    #[topic]
    pub mint: String,
    pub symbol: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub logouri: Option<String>,
    pub token_standard: Option<i16>,
    pub decimals: Option<i16>,
    pub spl_version: Option<i16>,
}
