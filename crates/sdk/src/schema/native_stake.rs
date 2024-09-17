use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
use step_ingestooor_derive::Schema;
use strum_macros::Display;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_time_native_stake_event")]
#[schema(
    name = "NativeStakeEvent",
    proc = "indexer.fn_insert_time_native_stake_event"
)]
pub struct NativeStakeEventSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub tx_id: String,
    #[topic]
    pub event_type: NativeStakeEventType,
    /// This field is exposed as a topic
    #[topic]
    pub stake_account_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub withdraw_auth_pubkey: Option<String>,
    /// This field is exposed as a topic
    #[topic]
    #[ts(optional)]
    pub stake_auth_pubkey: Option<String>,
    #[ts(type = "number")]
    pub amount: Decimal,
}

#[repr(u8)]
#[derive(Serialize, Deserialize, Display, Debug, Clone, ToSql, Default, TS, PartialEq, Eq)]
#[postgres(name = "type_native_stake_event_type")]
pub enum NativeStakeEventType {
    #[default]
    Delegate,
    Deactivate,
    Withdraw,
}

impl From<NativeStakeEventType> for ValueWrapper {
    fn from(item: NativeStakeEventType) -> Self {
        item.to_string().into()
    }
}
