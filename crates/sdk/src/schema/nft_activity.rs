use chrono::NaiveDateTime;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[schema(name = "NftActivity")]
pub struct NftActivitySchema {
    pub time: NaiveDateTime,
    #[topic]
    pub marketplace: String,
    #[topic]
    pub nft_pubkey: String,
    #[topic]
    pub seller: Option<String>,
    #[topic]
    pub buyer: Option<String>,
    pub token_name: String,
    pub token_id: Option<i32>,
    pub token_image: String,
    #[topic]
    pub collection_name: String,
    #[topic]
    pub collection_code: String,
    pub collection_image: String,
    #[topic]
    pub transaction_type: String,
    pub amount: Option<f64>,
    pub floor_price: f64,
    pub owner_count: f64,
    pub listed_count: f64,
    pub slug: String,
}
