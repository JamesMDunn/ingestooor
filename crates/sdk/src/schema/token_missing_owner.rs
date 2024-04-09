use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_wallet_incoming_token_without_owner")]
#[schema(
    name = "TokenMissingOwner",
    proc = "indexer.fn_insert_wallet_incoming_token_without_owner"
)]
pub struct TokenMissingOwnerSchema {
    pub time: NaiveDateTime,
    pub owner_pubkey: String,
    pub signature: String,
}
