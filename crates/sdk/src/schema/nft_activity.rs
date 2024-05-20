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
    #[topic]
    pub collection: String,
    #[topic]
    pub transaction_type: String,
    pub amount: Option<f64>,
}
