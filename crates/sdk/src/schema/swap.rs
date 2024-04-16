use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_token_swaps")]
#[schema(name = "Swap", proc = "indexer.fn_insert_time_token_swaps")]
pub struct SwapSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub program_pubkey: String,
    #[topic]
    pub swap_auth_pubkey: String,
    #[topic]
    pub in_mint_pubkey: String,
    #[topic]
    pub out_mint_pubkey: String,
    pub in_amount: Decimal,
    pub out_amount: Decimal,
    #[topic]
    pub referring_platform_account_pubkey: Option<String>,
    pub platform_referral_fee: Option<Decimal>,
    pub parent_amm_program_pubkey: Option<String>,
    #[topic]
    pub market_pubkey: Option<String>,
}
