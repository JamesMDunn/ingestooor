use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

/// This schema represents an NFT activity.
/// The topic prefix is `NftActivity`.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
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
    #[ts(optional)]
    pub seller: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub buyer: Option<String>,
    pub token_name: String,
    #[ts(optional)]
    pub token_id: Option<i32>,
    pub token_image: String,
    /// This field is exposed as a topic
    #[topic]
    pub collection_name: String,
    /// This field is exposed as a topic
    #[topic]
    pub collection_code: String,
    pub collection_image: String,
    /// This field is exposed as a topic
    #[topic]
    pub transaction_type: String,
    #[ts(optional)]
    pub amount: Option<f64>,
    pub floor_price: f64,
    pub owner_count: f64,
    pub listed_count: f64,
    pub slug: String,
}
