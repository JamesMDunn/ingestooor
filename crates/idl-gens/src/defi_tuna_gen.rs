use defituna::types::{MarketMaker, TunaPositionState};
anchor_lang::declare_program!(defituna);

impl From<MarketMaker> for step_ingestooor_sdk::dooot::defi_tuna::MarketMaker {
    fn from(value: MarketMaker) -> Self {
        match value {
            MarketMaker::Orca => step_ingestooor_sdk::dooot::defi_tuna::MarketMaker::Orca,
            MarketMaker::Fusion => step_ingestooor_sdk::dooot::defi_tuna::MarketMaker::Fusion,
        }
    }
}

impl From<TunaPositionState> for step_ingestooor_sdk::dooot::defi_tuna::TunaPositionState {
    fn from(value: TunaPositionState) -> Self {
        match value {
            TunaPositionState::Normal => {
                step_ingestooor_sdk::dooot::defi_tuna::TunaPositionState::Normal
            }
            TunaPositionState::Liquidated => {
                step_ingestooor_sdk::dooot::defi_tuna::TunaPositionState::Liquidated
            }
            TunaPositionState::ClosedByLimitOrder => {
                step_ingestooor_sdk::dooot::defi_tuna::TunaPositionState::ClosedByLimitOrder
            }
        }
    }
}
