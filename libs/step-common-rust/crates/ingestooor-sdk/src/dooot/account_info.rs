use postgres_types::ToSql;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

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
#[postgres(name = "type_account_metadata")]
#[dooot(
    name = "AccountMetadata",
    proc = "indexer.fn_insert_lookup_account_metadata"
)]
#[clickhouse(
    table = "incoming_lookup_account_info_dooot",
    queue = "account_metadata_dooot",
    flush_ms = 5000
)]
pub struct AccountMetadataDooot {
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
