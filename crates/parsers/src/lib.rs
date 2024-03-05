pub mod amm;
pub mod dex;
pub mod mint_underlyings;
pub mod sol_transfer;
pub mod swaps;
pub mod tokens;

use anyhow::Result;
use async_trait::async_trait;
use enum_dispatch::enum_dispatch;

use step_ingestooor_sdk::cache::CacheInstance;

use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::schema::Schema;

pub use amm::raydium_v4::RaydiumAmmV4;
pub use dex::openbook::parser::Openbook;
pub use dex::phoenix::parser::PhoenixV1;
pub use mint_underlyings::xstep::XStepStaking;
pub use sol_transfer::SolTransfer;

use step_ingestooor_sdk::transaction::TransactionLike;
pub use swaps::jupiter::*;
pub use tokens::TokenTransfer;

#[derive(Clone)]
pub enum TransactionParserFilter {
    ProgramId(String),
    AccountId(String),
}

#[async_trait]
#[enum_dispatch]
pub trait TransactionParserTrait {
    fn get_filters(&self) -> Vec<TransactionParserFilter>;
    /// Given a [DecodedTransaction], this function should parse the inner instructions and
    /// append any [Schema] to the input `schema` vector.
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: CacheInstance,
        rpc_client: RpcInstance,
    ) -> Result<()>;
}

#[enum_dispatch(TransactionParserTrait)]
pub enum TransactionParser {
    TokenTransfer,
    JupV6,
    PhoenixV1,
    SolTransfer,
    XStepStaking,
    Openbook,
    RaydiumAmmV4,
}

impl TransactionParser {
    pub fn get_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

impl Clone for TransactionParser {
    fn clone(&self) -> Self {
        match self {
            TransactionParser::TokenTransfer(_) => {
                TransactionParser::TokenTransfer(TokenTransfer {})
            }
            TransactionParser::JupV6(_) => TransactionParser::JupV6(JupV6 {}),
            TransactionParser::PhoenixV1(_) => TransactionParser::PhoenixV1(PhoenixV1 {}),
            TransactionParser::SolTransfer(_) => TransactionParser::SolTransfer(SolTransfer {}),
            TransactionParser::XStepStaking(_) => TransactionParser::XStepStaking(XStepStaking {}),
            TransactionParser::Openbook(_) => TransactionParser::Openbook(Openbook {}),
            &TransactionParser::RaydiumAmmV4(_) => TransactionParser::RaydiumAmmV4(RaydiumAmmV4 {}),
        }
    }
}

pub fn construct_all_parsers() -> Vec<TransactionParser> {
    vec![
        // TransactionParser::from(TokenTransfer),
        // TransactionParser::from(JupV6),
        // TransactionParser::from(PhoenixV1),
        // TransactionParser::from(SolTransfer),
        // TransactionParser::from(XStepStaking),
        // TransactionParser::from(Openbook),
        TransactionParser::from(RaydiumAmmV4),
    ]
}
