use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_wallet_claimable_balance")]
#[schema(
    name = "WalletClaimableBalance",
    proc = "indexer.fn_insert_time_wallet_claimable_balance"
)]
pub struct WalletClaimableBalance {
    pub time: NaiveDateTime,
    #[topic]
    pub program: String,
    #[topic]
    pub owner: String,
    // relates_to means market, farm, etc
    #[topic]
    pub relates_to: String,
    #[topic]
    pub relates_to_type: String,
    #[topic]
    pub mint: String,
    #[ts(type = "number")]
    pub amount: Decimal,
}
