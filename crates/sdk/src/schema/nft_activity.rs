use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

/// This schema represents an NFT activity.
/// The topic prefix is `NftActivity`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[schema(name = "NftActivity")]
pub struct NftActivitySchema {
    pub time: NaiveDateTime,
    /// This field is exposed as a topic
    #[topic]
    pub marketplace: String,
    /// This field is exposed as a topic
    #[topic]
    pub nft_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub seller: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    pub buyer: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    pub collection: String,
    /// This field is exposed as a topic
    #[topic]
    pub transaction_type: String,
    pub amount: Option<f64>,
}
