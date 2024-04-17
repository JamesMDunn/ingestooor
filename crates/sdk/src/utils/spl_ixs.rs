use serde::{Deserialize, Serialize};
use serde_with::{serde_as, DisplayFromStr};
use solana_account_decoder::parse_token::UiTokenAmount;

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
pub enum SPLParsedInstruction {
    SOLTransfer(SPLParsedIxWithInfo<SOLTransferInfo>),
    TokenInitializeMint(SPLParsedIxWithInfo<TokenInitializeMintIx>),
    TokenTransfer(SPLParsedIxWithInfo<TokenTransferIx>),
    TokenTransferChecked(SPLParsedIxWithInfo<TokenTransferCheckedIx>),
    TokenMintTo(SPLParsedIxWithInfo<TokenMintToIx>),
    TokenMintToChecked(SPLParsedIxWithInfo<TokenMintToCheckedIx>),
    TokenBurn(SPLParsedIxWithInfo<TokenBurnIx>),
    TokenBurnChecked(SPLParsedIxWithInfo<TokenBurnCheckedIx>),
    TokenInitializeAccount(SPLParsedIxWithInfo<TokenInitializeAccountIx>),
}

#[derive(Deserialize, Serialize)]
pub struct SPLParsedIxWithInfo<T> {
    #[serde(rename = "type")]
    pub kind: String,
    pub info: T,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SOLTransferInfo {
    pub destination: String,
    pub lamports: u64,
    pub source: String,
}

/// Encompasses both `initializeMint` and `initializeMint2`
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInitializeMintIx {
    pub decimals: u8,
    pub mint: String,
    pub mint_authority: String,
    pub freeze_authority: Option<String>,
}

#[serde_as]
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenTransferIx {
    pub source: String,
    pub destination: String,
    pub authority: String,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenTransferCheckedIx {
    pub source: String,
    pub destination: String,
    pub authority: String,
    pub token_amount: UiTokenAmount,
}

#[serde_as]
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenMintToIx {
    pub account: String,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
    pub mint: String,
    pub mint_authority: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenMintToCheckedIx {
    pub account: String,
    pub mint: String,
    pub mint_authority: String,
    pub token_amount: UiTokenAmount,
}

#[serde_as]
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenBurnIx {
    pub account: String,
    #[serde_as(as = "DisplayFromStr")]
    pub amount: u64,
    pub authority: String,
    pub mint: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenBurnCheckedIx {
    pub mint: String,
    pub account: String,
    pub authority: String,
    pub token_amount: UiTokenAmount,
}

/// Encompasses all 3 account initialization types:
/// - initializeAccount
/// - initializeAccount2
/// - initializeAccount3
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInitializeAccountIx {
    pub account: String,
    pub mint: String,
    pub owner: String,
}
