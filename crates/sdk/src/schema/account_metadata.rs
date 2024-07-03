use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_account_metadata")]
#[schema(
    name = "AccountMetadata",
    proc = "indexer.fn_insert_lookup_account_metadata"
)]
pub struct AccountMetadata {
    //key
    pub account_pubkey: String,

    //on a project account
    #[ts(optional)]
    pub tr_project_name: Option<String>,

    //on a referrer account
    #[ts(optional)]
    pub tr_project_key: Option<String>,
    #[ts(optional)]
    pub tr_referral_account_name: Option<String>,

    //on a referrer token account
    #[ts(optional)]
    pub tr_referral_account_key: Option<String>,
}
