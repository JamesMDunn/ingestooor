use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use step_ingestooor_clickhouse_derive::ClickhouseDooot;
use step_ingestooor_derive::Dooot;
use ts_rs::TS;

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "DefiTunaFusionPoolGlobal")]
#[clickhouse(
    table = "incoming_ps_defituna_fusion_pool_global_dooot",
    queue = "ps_defituna_fusion_pool_global_dooot",
    flush_ms = 5000
)]
pub struct PsDefiTunaFusionPoolGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub mint_a: String,
    pub mint_b: String,
    pub vault_a: String,
    pub vault_b: String,
    pub tick_spacing: i32,
    pub fee_rate: i32,
    pub protocol_fee_rate: i32,
    pub clp_to_olp_reward_ratio: i32,
    pub order_protocol_fee_rate: i32,
    pub liquidity: u128,
    pub sqrt_price: u128,   
    pub tick_current_index: i32,
    pub protocol_fee_owed_a: u64,
    pub protocol_fee_owed_b: u64,
    pub olp_fee_owed_a: u64,
    pub olp_fee_owed_b: u64,
    pub fee_growth_global_a: u128,
    pub fee_growth_global_b: u128,
    pub orders_total_amount_a: u64,
    pub orders_total_amount_b: u64,
    pub orders_filled_amount_a: u64,
    pub orders_filled_amount_b: u64,
    pub closed: bool,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "DefiTunaLendingPositionUser")]
#[clickhouse(
    table = "incoming_ps_defituna_lending_position_user_dooot",
    queue = "ps_defituna_lending_position_user_dooot",
    flush_ms = 5000
)]
pub struct PsDefiTunaLendingPositionUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub user: String,
    pub mint: String,
    pub deposited_funds: u64,
    pub deposited_shares: u64,
    pub closed: bool,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "DefiTunaMarket")]
#[clickhouse(
    table = "incoming_ps_defituna_market_dooot",
    queue = "ps_defituna_market_dooot",
    flush_ms = 5000
)]
pub struct PsDefiTunaMarketDooot {
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    /// u64
    pub borrowed_shares_a: u64,
    /// u64
    pub borrowed_shares_b: u64,
    /// u64
    pub borrow_limit_a: u64,
    /// u64
    pub borrow_limit_b: u64,
    pub closed: bool,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "DefiTunaTunaPositionUser")]
#[clickhouse(
    table = "incoming_ps_defituna_tuna_position_user_dooot",
    queue = "ps_defituna_tuna_position_user_dooot",
    flush_ms = 5000
)]
pub struct PsDefiTunaTunaPositionUserDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub user: String,
    pub pool_pubkey: String,
    pub position_mint: String,
    pub liquidity: u128,
    pub tick_lower_index: i32,
    pub tick_upper_index: i32,
    pub loan_shares_a: u64,
    pub loan_shares_b: u64,
    pub loan_funds_a: u64,
    pub loan_funds_b: u64,
    pub leftovers_a: u64,
    pub leftovers_b: u64,
    pub tick_entry_index: i32,
    pub tick_stop_loss_index: i32,
    pub compounded_yield_a: u64,
    pub compounded_yield_b: u64,
    pub closed: bool,
}

#[derive(
    Serialize,
    Deserialize,
    Debug,
    Clone,
    Default,
    Dooot,
    TS,
    ClickhouseDooot,
    clickhouse::Row,
)]
#[dooot(name = "DefiTunaVaultGlobal")]
#[clickhouse(
    table = "incoming_ps_defituna_vault_global_dooot",
    queue = "ps_defituna_vault_global_dooot",
    flush_ms = 5000
)]
pub struct PsDefiTunaVaultGlobalDooot {
    #[serde(
        serialize_with = "crate::serde::ch_naive_date_time::serialize_ch_naive_date_time",
        deserialize_with = "crate::serde::ch_naive_date_time::deserialize_ch_naive_date_time"
    )]
    pub time: NaiveDateTime,
    pub mint: String,
    pub deposited_funds: u64,
    pub deposited_shares: u64,
    pub borrowed_funds: u64,
    pub borrowed_shares: u64,
    pub unpaid_debt_shares: u64,
    pub interest_rate: u64,
    pub last_update_timestamp: u64,
    pub supply_limit: u64,
    pub closed: bool,
}
