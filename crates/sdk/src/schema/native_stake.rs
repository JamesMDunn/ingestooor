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
    name = "StakeEvent",
    proc = "indexer.fn_insert_time_native_stake_event"
)]
pub struct NativeStakeEventSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub event_type: NativeStakeEventType,
    /// This field is exposed as a topic
    #[topic]
    pub stake_account_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub withdraw_auth_pubkey: String,
    /// This field is exposed as a topic
    #[topic]
    pub stake_auth_pubkey: String,
    #[ts(type = "number")]
    pub account_balance: Decimal,
}

#[repr(u8)]
#[derive(Serialize, Deserialize, Display, Debug, Clone, ToSql, Default, TS)]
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
