use bytes::BufMut;
use chrono::NaiveDateTime;
use postgres_types::{to_sql_checked, ToSql};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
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
#[postgres(name = "type_vault_balances")]
#[dooot(name = "VaultBalances", proc = "indexer.fn_insert_vault_balances")]
#[clickhouse(
    table = "time_vault_balances",
    queue = "vault_balances",
    flush_ms = 5000
)]
pub struct VaultBalancesDooot {
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    #[ts(type = "number[]")]
    pub vault_balances: Vec<Decimal>,
}

/// This dooot represents an Orca Liquidity changes.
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
#[postgres(name = "type_liquidity_pool_changes")]
#[dooot(
    name = "LiquidityChangeEvent",
    proc = "indexer.fn_insert_time_liquidity_pool_change"
)]
#[clickhouse(
    table = "time_liquidity_change_event",
    queue = "liquidity_change_event",
    flush_ms = 5000
)]
pub struct LiquidityChangeEventDooot {
    pub time: NaiveDateTime,
    pub owner: String,
    pub pool: String,
    pub mints: Vec<String>,
    #[ts(type = "number[]")]
    pub amounts: Vec<Decimal>,
}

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
#[postgres(name = "type_liquidity_pool_info")]
#[dooot(
    name = "LPInfoGState",
    proc = "indexer.fn_insert_lookup_liquidity_pool_info"
)]
#[clickhouse(
    table = "lookup_lp_info_gstate",
    queue = "lp_info_gstate",
    flush_ms = 5000
)]
pub struct LPInfoGStateDooot {
    pub pool: String,
    pub program: String,
    //can be None on pools that dont share a common mint (ex. clmm)
    pub lp_mint: Option<String>,
    pub underlyings: Vec<LPInfoUnderlyingMintVault>,
    #[ts(type = "number")]
    pub curve_type: CurveType,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
#[postgres(name = "type_underlying_mint_vault_text")]
pub struct LPInfoUnderlyingMintVault {
    pub mint: String,
    pub vault: String,
}

impl From<LPInfoUnderlyingMintVault> for ValueWrapper {
    fn from(underlying: LPInfoUnderlyingMintVault) -> Self {
        format!("{}:{}", underlying.mint, underlying.vault).into()
    }
}

#[derive(serde_repr::Serialize_repr, serde_repr::Deserialize_repr, Debug, Clone, Default, TS)]
#[repr(u16)]
pub enum CurveType {
    ConstantProduct,
    ConstantPrice,
    Stable,
    ConstantProductWithOffset,
    ConcentratedLiquidity, //aka CLMM; injecting into the "4" spot for backward compat
    StableWithOffset,
    #[default]
    Unknown,
    DynamicLiquidity,
}

impl ToSql for CurveType {
    fn to_sql(
        &self,
        ty: &postgres_types::Type,
        out: &mut bytes::BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>>
    where
        Self: Sized,
    {
        match ty {
            &postgres_types::Type::INT2 => {
                out.put_u16(self.clone() as u16);

                Ok(postgres_types::IsNull::No)
            }
            _ => Err(Box::from(
                "Cannot parse CurveType into anything other than smallint",
            )),
        }
    }

    fn accepts(ty: &postgres_types::Type) -> bool
    where
        Self: Sized,
    {
        matches!(ty, &postgres_types::Type::INT2)
    }

    to_sql_checked!();
}

//for expressing curve type in an expression
impl From<CurveType> for ValueWrapper {
    fn from(curve_type: CurveType) -> Self {
        match curve_type {
            CurveType::ConstantProduct => "ConstantProduct".to_string().into(),
            CurveType::ConstantPrice => "ConstantPrice".to_string().into(),
            CurveType::Stable => "Stable".to_string().into(),
            CurveType::ConstantProductWithOffset => "ConstantProductWithOffset".to_string().into(),
            CurveType::ConcentratedLiquidity => "ConcentratedLiquidity".to_string().into(),
            CurveType::StableWithOffset => "StableWithOffset".to_string().into(),
            CurveType::Unknown => "Unknown".to_string().into(),
            CurveType::DynamicLiquidity => "DynamicLiquidity".to_string().into(),
        }
    }
}
