use bytes::BytesMut;
use enum_dispatch::enum_dispatch;
use postgres_types::ToSql;
use serde::{Deserialize, Serialize};

pub mod account_info;
pub mod clmm;
pub mod clob_fill;
pub mod defi_tuna;
pub mod dlmm;
pub mod farms;
pub mod lending;
pub mod liquidity;
pub mod managed_account;
pub mod mint_metadata;
pub mod mint_underlyings;
pub mod native_stake;
pub mod nft_activity;
pub mod nx;
pub mod open_order;
pub mod oracle_price;
pub mod order_book;
pub mod repeating_order;
pub mod reward_options;
pub mod slot_stats;
pub mod sol_balance;
pub mod spl;
pub mod subscriptions;
pub mod swap;
pub mod token_missing_owner;
pub mod token_price;
pub mod vaults;
pub mod wallet_claimable_balance;
pub mod yield_bearing;

#[doc(inline)]
pub use account_info::*;
#[doc(inline)]
pub use clmm::*;
#[doc(inline)]
pub use clob_fill::*;
#[doc(inline)]
pub use defi_tuna::*;
#[doc(inline)]
pub use dlmm::*;
#[doc(inline)]
pub use farms::*;
#[doc(inline)]
pub use lending::*;
#[doc(inline)]
pub use liquidity::*;
#[doc(inline)]
pub use managed_account::*;
#[doc(inline)]
pub use mint_metadata::*;
#[doc(inline)]
pub use mint_underlyings::*;
#[doc(inline)]
pub use native_stake::*;
#[doc(inline)]
pub use nft_activity::*;
#[doc(inline)]
pub use nx::*;
#[doc(inline)]
pub use open_order::*;
#[doc(inline)]
pub use oracle_price::*;
#[doc(inline)]
pub use order_book::*;
#[doc(inline)]
pub use repeating_order::*;
#[doc(inline)]
pub use reward_options::*;
#[doc(inline)]
pub use slot_stats::*;
#[doc(inline)]
pub use sol_balance::*;
#[doc(inline)]
pub use spl::*;
use strum_macros::EnumIter;
#[doc(inline)]
pub use subscriptions::*;
#[doc(inline)]
pub use swap::*;
#[doc(inline)]
pub use token_missing_owner::*;
#[doc(inline)]
pub use token_price::*;
use ts_rs::TS;
#[doc(inline)]
pub use vaults::*;
#[doc(inline)]
pub use wallet_claimable_balance::*;
#[doc(inline)]
pub use yield_bearing::*;

#[enum_dispatch]
pub trait ClickhouseDoootTrait: DoootTrait + Default {
    fn get_table_name(&self) -> Option<&'static str> {
        None
    }

    fn get_queue_name(&self) -> Option<&'static str>;

    fn get_flush_ms(&self) -> u64;
}

#[enum_dispatch]
pub trait DoootTrait {
    fn get_proc_name(&self) -> Option<&'static str>;
    /// The name of the dooot STRUCT, used for binding to the CH_EXCHANGE
    fn get_dooot_name(&self) -> &'static str;
    fn get_topics(&self) -> Vec<String>;
    fn get_expr_context(&self) -> evalexpr::HashMapContext;
}

#[enum_dispatch(DoootTrait, ClickhouseDoootTrait)]
#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, TS)]
#[serde(tag = "t")]
pub enum Dooot {
    AccountMetadata(AccountInfoDooot),
    ClmmGlobal(ClmmGlobalDooot),
    ClmmUser(ClmmUserDooot),
    ClmmTickGlobal(ClmmTickGlobalDooot),
    ClobFillGlobal(ClobFillGlobalDooot),
    OraclePriceEvent(OraclePriceEventDooot),
    DlmmGlobal(DlmmGlobalDooot),
    DlmmUser(DlmmUserDooot),
    FarmInfo(FarmInfoDooot),
    FarmGlobal(FarmGlobalDooot),
    FarmUser(FarmUserDooot),
    RepeatingOrderUser(RepeatingOrderUserDooot),
    LendingGlobal(LendingGlobalDooot),
    LendingUser(LendingUserDooot),
    LiquidityChangeEvent(LiquidityChangeEventDooot),
    LPInfo(LPInfoDooot),
    MintInfo(MintInfoDooot),
    MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot),
    ManagedAccountUser(ManagedAccountUserDooot),
    NativeStakeEvent(NativeStakeEventDooot),
    NftEvent(NftEventDooot),
    ClobUser(ClobUserDooot),
    ClobOrderBookGlobal(ClobGlobalDooot),
    SlotStats(SlotStatsGlobalDooot),
    SolBalanceUser(SolBalanceUserDooot),
    SolTransferEvent(SolTransferEventDooot),
    TokenTransferEvent(TokenTransferEventDooot),
    TokenBalanceUser(TokenBalanceUserDooot),
    MintSupplyGlobal(MintSupplyGlobalDooot),
    SwapEvent(SwapEventDooot),
    TokenMissingOwner(TokenMissingOwnerGlobalDooot),
    ClaimableBalanceUser(ClaimableBalanceUserDooot),
    TokenPriceGlobal(TokenPriceGlobalDooot),
    RewardOptionUser(RewardOptionUserDooot),
    VaultInfo(VaultInfoDooot),
    SubscriptionUser(SubscriptionUserDooot),
    SubscriptionPurchaseEvent(SubscriptionPurchaseEventDooot),
    YieldBearingGlobal(YieldBearingGlobalDooot),
    PsDefiTunaFusionPool(PsDefiTunaFusionPoolDooot),
    PsDefiTunaLendingPosition(PsDefiTunaLendingPositionDooot),
    PsDefiTunaMarket(PsDefiTunaMarketDooot),
    PsDefiTunaTunaPosition(PsDefiTunaTunaPositionDooot),
    PsDefiTunaVault(PsDefiTunaVaultDooot),
    PsNxLendPosition(PsNxLendPositionDooot),
    PsNxLeverageMarginPool(PsNxLeverageMarginPoolDooot),
    PsNxLendVSolPool(PsNxLendVSolPoolDooot),
    PsNxLeverageMarginAccount(PsNxLeverageMarginAccountDooot),
    PsNxLendSolayerPool(PsNxLendSolayerPoolDooot),
    PsNxLeverageJupiterAccount(PsNxLeverageJupiterAccountDooot),
    PsNxLendLendingAccount(PsNxLendLendingAccountDooot),
    PsNxLendLendingPool(PsNxLendLendingPoolDooot),
    PsNxLendVSolPosition(PsNxLendVSolPositionDooot),
    PsNxLendFragmetricPool(PsNxLendFragmetricPoolDooot),
    PsNxLendFragmetricUser(PsNxLendFragmetricUserDooot),
}

/// Unused, but required for ClickhouseDoootTrait
impl Default for Dooot {
    fn default() -> Self {
        Dooot::NativeStakeEvent(NativeStakeEventDooot::default())
    }
}

//frustrating this cant be generated by the enum_dispatch macro
//could write a derive macro for this if we wanted
impl ToSql for Dooot {
    fn to_sql(
        &self,
        ty: &tokio_postgres::types::Type,
        out: &mut BytesMut,
    ) -> Result<tokio_postgres::types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        match self {
            Dooot::NativeStakeEvent(s) => s.to_sql(ty, out),
            Dooot::SolTransferEvent(s) => s.to_sql(ty, out),
            Dooot::TokenTransferEvent(s) => s.to_sql(ty, out),
            Dooot::TokenBalanceUser(s) => s.to_sql(ty, out),
            Dooot::MintSupplyGlobal(s) => s.to_sql(ty, out),
            Dooot::MintUnderlyingsGlobal(s) => s.to_sql(ty, out),
            Dooot::SwapEvent(s) => s.to_sql(ty, out),
            Dooot::ClobFillGlobal(s) => s.to_sql(ty, out),
            Dooot::SlotStats(s) => s.to_sql(ty, out),
            Dooot::TokenMissingOwner(s) => s.to_sql(ty, out),
            Dooot::MintInfo(s) => s.to_sql(ty, out),
            Dooot::AccountMetadata(s) => s.to_sql(ty, out),
            Dooot::OraclePriceEvent(_s) => {
                Err("OraclePriceEventDooot cannot write to the database".into())
            }
            Dooot::NftEvent(_s) => Err("NftActivityDooot cannot write to the database".into()),
            Dooot::ClobOrderBookGlobal(s) => s.to_sql(ty, out),
            Dooot::ClobUser(s) => s.to_sql(ty, out),
            Dooot::RepeatingOrderUser(_s) => {
                Err("RepeatingOrderUserDooot cannot write to postgres".into())
            }
            Dooot::ManagedAccountUser(_s) => {
                Err("ManagedAccountUserDooot cannot write to postgres".into())
            }
            Dooot::LendingGlobal(s) => s.to_sql(ty, out),
            Dooot::LendingUser(s) => s.to_sql(ty, out),
            Dooot::ClaimableBalanceUser(s) => s.to_sql(ty, out),
            Dooot::ClmmGlobal(s) => s.to_sql(ty, out),
            Dooot::ClmmUser(s) => s.to_sql(ty, out),
            Dooot::ClmmTickGlobal(_s) => Err("ClmmTickGlobalDooot cannot write to postgres".into()),
            Dooot::SolBalanceUser(s) => s.to_sql(ty, out),
            Dooot::LiquidityChangeEvent(s) => s.to_sql(ty, out),
            Dooot::LPInfo(s) => s.to_sql(ty, out),
            Dooot::DlmmGlobal(_s) => Err("DlmmGlobalDooot cannot write to postgres".into()),
            Dooot::DlmmUser(_s) => Err("DlmmUserDooot cannot write to postgres".into()),
            Dooot::FarmInfo(_s) => Err("FarmInfoDooot cannot write to postgres".into()),
            Dooot::FarmGlobal(_s) => Err("FarmGlobalDooot cannot write to postgres".into()),
            Dooot::FarmUser(_s) => Err("FarmUserDooot cannot write to postgres".into()),
            Dooot::TokenPriceGlobal(_s) => {
                Err("TokenPriceGlobalDooot cannot write to the database".into())
            }
            Dooot::RewardOptionUser(_s) => {
                Err("RewardOptionUserDooot cannot write to the database".into())
            }
            Dooot::VaultInfo(_s) => Err("VaultInfoDooot cannot write to postgres".into()),
            Dooot::SubscriptionUser(_s) => {
                Err("SubscriptionUserDooot cannot write to postgres".into())
            }
            Dooot::SubscriptionPurchaseEvent(_s) => {
                Err("SubscriptionPurchaseEventDooot cannot write to postgres".into())
            }
            Dooot::YieldBearingGlobal(_s) => {
                Err("YieldBearingGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaFusionPool(_s) => {
                Err("DefiTunaFusionPoolGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaLendingPosition(_s) => {
                Err("DefiTunaLendingPositionUserDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaTunaPosition(_s) => {
                Err("DefiTunaTunaPositionUserDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaVault(_s) => {
                Err("DefiTunaVaultGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaMarket(_s) => {
                Err("DefiTunaMarketDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendPosition(_s) => {
                Err("NxLendPositionDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageMarginPool(_s) => {
                Err("NxLendMarginPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendVSolPool(_s) => {
                Err("NxLendVSolPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageMarginAccount(_s) => {
                Err("NxLeverageMarginAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendSolayerPool(_s) => {
                Err("NxLendSolayerPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageJupiterAccount(_s) => {
                Err("NxLeverageJupiterAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendLendingAccount(_s) => {
                Err("NxLendLendingAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendLendingPool(_s) => {
                Err("NxLendLendingPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendVSolPosition(_s) => {
                Err("NxLendVSolPositionDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendFragmetricPool(_s) => {
                Err("NxLendFragmetricPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendFragmetricUser(_s) => {
                Err("NxLendFragmetricUserDooot cannot write to postgres".into())
            }
        }
    }

    fn accepts(_ty: &postgres_types::Type) -> bool
    where
        Self: Sized,
    {
        // Getting an `entered unreachable code` error? Uncomment and check
        // The last logged type is the problem child, most likely
        // log::error!("{:?}", _ty);
        true
    }

    fn to_sql_checked(
        &self,
        ty: &postgres_types::Type,
        out: &mut BytesMut,
    ) -> Result<postgres_types::IsNull, Box<dyn std::error::Error + Sync + Send>> {
        match self {
            Dooot::NativeStakeEvent(s) => s.to_sql_checked(ty, out),
            Dooot::SolTransferEvent(s) => s.to_sql_checked(ty, out),
            Dooot::TokenTransferEvent(s) => s.to_sql_checked(ty, out),
            Dooot::TokenBalanceUser(s) => s.to_sql_checked(ty, out),
            Dooot::MintSupplyGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::MintUnderlyingsGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::SwapEvent(s) => s.to_sql_checked(ty, out),
            Dooot::ClobFillGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::SlotStats(s) => s.to_sql_checked(ty, out),
            Dooot::TokenMissingOwner(s) => s.to_sql_checked(ty, out),
            Dooot::MintInfo(s) => s.to_sql_checked(ty, out),
            Dooot::AccountMetadata(s) => s.to_sql_checked(ty, out),
            Dooot::OraclePriceEvent(_s) => {
                Err("OraclePriceEventDooot cannot write to the database".into())
            }
            Dooot::NftEvent(_s) => Err("NftActivityDooot cannot write to the database".into()),
            Dooot::ClobOrderBookGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::ClobUser(s) => s.to_sql_checked(ty, out),
            Dooot::LendingGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::LendingUser(s) => s.to_sql_checked(ty, out),
            Dooot::RepeatingOrderUser(_s) => {
                Err("RepeatingOrderUserDooot cannot write to postgres".into())
            }
            Dooot::ManagedAccountUser(_s) => {
                Err("ManagedAccountUserDooot cannot write to postgres".into())
            }
            Dooot::ClaimableBalanceUser(s) => s.to_sql(ty, out),
            Dooot::ClmmGlobal(s) => s.to_sql_checked(ty, out),
            Dooot::ClmmUser(s) => s.to_sql_checked(ty, out),
            Dooot::ClmmTickGlobal(_s) => Err("ClmmTickGlobalDooot cannot write to postgres".into()),
            Dooot::SolBalanceUser(s) => s.to_sql_checked(ty, out),
            Dooot::LiquidityChangeEvent(s) => s.to_sql_checked(ty, out),
            Dooot::LPInfo(s) => s.to_sql_checked(ty, out),
            Dooot::DlmmGlobal(_s) => Err("DlmmGlobalDooot cannot write to postgres".into()),
            Dooot::DlmmUser(_s) => Err("DlmmUserDooot cannot write to postgres".into()),
            Dooot::FarmInfo(_s) => Err("FarmInfoDooot cannot write to postgres".into()),
            Dooot::FarmGlobal(_s) => Err("FarmGlobalDooot cannot write to postgres".into()),
            Dooot::FarmUser(_s) => Err("FarmUserDooot cannot write to postgres".into()),
            Dooot::TokenPriceGlobal(_s) => {
                Err("TokenPriceGlobalDooot cannot write to the database".into())
            }
            Dooot::RewardOptionUser(_s) => {
                Err("RewardOptionUserDooot cannot write to the database".into())
            }
            Dooot::VaultInfo(_s) => Err("VaultInfoDooot cannot write to postgres".into()),
            Dooot::SubscriptionUser(_s) => {
                Err("SubscriptionUserDooot cannot write to postgres".into())
            }
            Dooot::SubscriptionPurchaseEvent(_s) => {
                Err("SubscriptionPurchaseEventDooot cannot write to postgres".into())
            }
            Dooot::YieldBearingGlobal(_s) => {
                Err("YieldBearingGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaFusionPool(_s) => {
                Err("DefiTunaFusionPoolGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaLendingPosition(_s) => {
                Err("DefiTunaLendingPositionUserDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaTunaPosition(_s) => {
                Err("DefiTunaTunaPositionUserDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaVault(_s) => {
                Err("DefiTunaVaultGlobalDooot cannot write to postgres".into())
            }
            Dooot::PsDefiTunaMarket(_s) => {
                Err("DefiTunaMarketDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendPosition(_s) => {
                Err("NxLendPositionDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageMarginPool(_s) => {
                Err("NxLeverageMarginPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendVSolPool(_s) => {
                Err("NxLendVSolPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageMarginAccount(_s) => {
                Err("NxLeverageMarginAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendSolayerPool(_s) => {
                Err("NxLendSolayerPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLeverageJupiterAccount(_s) => {
                Err("NxLeverageJupiterAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendLendingAccount(_s) => {
                Err("NxLendLendingAccountDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendLendingPool(_s) => {
                Err("NxLendLendingPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendVSolPosition(_s) => {
                Err("NxLendVSolPositionDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendFragmetricPool(_s) => {
                Err("NxLendFragmetricPoolDooot cannot write to postgres".into())
            }
            Dooot::PsNxLendFragmetricUser(_s) => {
                Err("NxLendFragmetricUserDooot cannot write to postgres".into())
            }
        }
    }
}
