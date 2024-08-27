use bytes::BufMut;
use chrono::NaiveDateTime;
use postgres_types::{to_sql_checked, ToSql};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_common_rust::evalexpr::ValueWrapper;
use step_ingestooor_derive::Schema;
use ts_rs::TS;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_vault_balances")]
#[schema(name = "VaultBalances", proc = "indexer.fn_insert_vault_balances")]
pub struct VaultBalancesSchema {
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    #[ts(type = "number[]")]
    pub vault_balances: Vec<Decimal>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_user_lp_positions")]
#[schema(
    name = "LPPositionUState",
    proc = "indexer.fn_insert_user_lp_positions"
)]
pub struct LPPositionUStateSchema {
    pub time: NaiveDateTime,
    pub user_pubkey: String,
    pub pool_pubkey: String,
    pub position_account_pubkey: String,
    #[ts(type = "number[]")]
    pub underlying_tokens: Vec<Decimal>,
    pub underlying_mints: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_insert_pool_parts")]
#[schema(name = "LPPoolParts", proc = "indexer.fn_insert_pool_parts")]
pub struct LPPoolPartsSchema {
    pub time: NaiveDateTime,
    pub pool_pubkey: String,
    pub parts_account_pubkey: String,
    pub part_index: i32,
    pub parts: Vec<PoolPart>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, TS)]
pub struct PoolPart {
    #[ts(type = "number")]
    pub shares: String,
    #[ts(type = "number[]")]
    pub token_amounts: Vec<Decimal>,
    #[ts(type = "number[]")]
    pub fee_amounts: Vec<Decimal>,
}

impl From<PoolPart> for ValueWrapper {
    fn from(value: PoolPart) -> Self {
        // This is only called when ref'd in an expression in broadcaster
        let shares_parsed = value.shares.to_string().parse::<f64>().unwrap();
        let token_amounts_parsed = value
            .token_amounts
            .iter()
            .map(|x| evalexpr::Value::Float(x.to_string().parse::<f64>().unwrap()))
            .collect::<Vec<_>>();
        let fee_amounts_parsed = value
            .fee_amounts
            .iter()
            .map(|x| evalexpr::Value::Float(x.to_string().parse::<f64>().unwrap()))
            .collect::<Vec<_>>();

        Self::new(evalexpr::Value::Tuple(vec![
            evalexpr::Value::Float(shares_parsed),
            evalexpr::Value::Tuple(token_amounts_parsed),
            evalexpr::Value::Tuple(fee_amounts_parsed),
        ]))
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_user_pool_part_position")]
#[schema(
    name = "LPUserPoolPartPosition",
    proc = "indexer.fn_insert_pool_part_positions"
)]
pub struct LPUserPoolPartPositionSchema {
    pub time: NaiveDateTime,
    pub pool_part_pubkey: String,
    pub user_pubkey: String,
    #[ts(type = "number[]")]
    pub shares: Vec<String>,
    pub position_mint_pubkey: Option<String>,
    #[ts(type = "number[]")]
    pub fees_claimed: Vec<Decimal>,
}

/// This schema represents an Orca Liquidity changes.
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_pool_liquidity_changes")]
#[schema(
    name = "LiquidityChangeEvent",
    proc = "indexer.fn_insert_time_pool_liquidity_change"
)]
pub struct LiquidityChangeEventSchema {
    pub time: NaiveDateTime,
    pub owner: String,
    pub pool: String,
    pub mint: Vec<String>,
    #[ts(type = "number[]")]
    pub amount: Vec<Decimal>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_liquidity_pool_info")]
#[schema(
    name = "LPInfoGState",
    proc = "indexer.fn_insert_lookup_liquidity_pool_info"
)]
pub struct LPInfoGStateSchema {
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

#[derive(Serialize, Deserialize, Debug, Clone, Default, TS)]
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
#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema, TS)]
#[postgres(name = "type_pool_liquidity_information")]
#[schema(
    name = "Liquidity",
    proc = "indexer.fn_insert_time_pool_liquidity_information"
)]
pub struct LPInfoSchema {
    pub pool: String,
    pub lp_mint: Option<String>,
    pub underlying_mints: Vec<String>,
    pub underlying_vaults: Vec<String>,
}
