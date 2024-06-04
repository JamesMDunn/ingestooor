use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use borsh::BorshDeserialize;
use step_ingestooor_idl_gens::openbook_v2_gen::{BookSide, EventUnion, InstructionUnion, Market};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{ClobBookSchema, ClobFillSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        events::{self, get_program_events_from_logs},
        util_fns::get_partially_decoded_variant,
    },
};
use tokio::sync::Mutex;

use crate::TransactionParserFilter;

pub const OPENBOOK_V2_PROGRAM: &str = "opnb2LAfJYbRMAHHvqjCwQxanZn7ReEHp1k81EohpZb";

pub struct OpenbookV2;

#[async_trait]
impl crate::TransactionParserTrait for OpenbookV2 {
    fn get_name(&self) -> &'static str {
        "Openbook v2"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            OPENBOOK_V2_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        cache: Arc<Mutex<impl CacheLike>>,
        connection: RpcInstance,
    ) -> Result<()> {
        let mut events_union =
            get_program_events_from_logs(decoded_transaction.get_logs(), OPENBOOK_V2_PROGRAM)
                .iter()
                .filter_map(|e| EventUnion::try_from_slice(e).ok())
                .collect::<Vec<EventUnion>>();

        for event in &events_union {
            match event {
                // FillLog emitted on consumeEvents instruction or placeTakeOrder
                EventUnion::FillLog(fill) => {
                    let market_pubkey = fill.market.to_string();
                    println!("market pubkey {:?}", market_pubkey);
                    let market_data = decoded_transaction
                        .get_account_data_after(&market_pubkey)?
                        .ok_or_else(|| anyhow!("Market data not found: {}", &market_pubkey))?;
                    let market = Market::try_from_slice(&market_data[8..])
                        .map_err(|e| anyhow!("Failed to parse market: {}", e))?;
                    println!("base_decimals {:?}", market.base_decimals);

                    let base_qty = fill.quantity as f64 / 100.0;
                    let price = fill.price as f64 / 10000.0; //todo is this correct for all?

                    let buy_side = fill.taker_side == 1;

                    // can load the maker open order acc here

                    let clob = ClobFillSchema {
                        price,
                        base_qty,
                        maker_fee: 0.0,
                        referral_fee: 1.0,
                        taker_fee: 1.0,
                        base_mint_pubkey: market.base_mint.to_string(),
                        maker_pubkey: fill.maker.to_string(),
                        program_id: 1, //todo
                        buy_side,
                        market_pubkey,
                        quote_mint_pubkey: market.quote_mint.to_string(),
                        taker_pubkey: fill.taker.to_string(),
                        time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                        referrer_pubkey: None,
                    };
                    schema.push(Schema::ClobFill(clob));
                }
                // EventUnion::OpenOrdersPositionLog(oo) => {
                //
                // }
                _ => continue,
            }
        }

        for ix in decoded_transaction.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            if part_dec.program_id != OPENBOOK_V2_PROGRAM {
                continue;
            }

            let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
            let ix_decoded = match InstructionUnion::try_from_slice(&ix_bytes) {
                Ok(union) => union,
                Err(_) => {
                    log::warn!(
                        "Unknown ix variant for Openbook v2. Bytes: {:?} Sig: {}",
                        &ix_bytes[..8],
                        decoded_transaction.get_signature(),
                    );
                    continue;
                }
            };

            match ix_decoded {
                InstructionUnion::PlaceTakeOrder(ix) => {
                    let market_pubkey = &part_dec.accounts[2];
                    let bids_pubkey = &part_dec.accounts[4];
                    let bids_datum = decoded_transaction
                        .get_account_data_after(&bids_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Bids data not found in PlaceTakeOrder: {}", &bids_pubkey)
                        })?;
                    let bids = BookSide::try_from_slice(&bids_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse bids: {}", e))?;

                    let bids_qty = bids.roots.iter().fold(0, |acc, x| acc + x.leaf_count)
                        + bids
                            .reserved_roots
                            .iter()
                            .fold(0, |acc, x| acc + x.leaf_count);
                    let asks_pubkey = &part_dec.accounts[5];
                    let asks_datum = decoded_transaction
                        .get_account_data_after(&asks_pubkey)?
                        .ok_or_else(|| {
                            anyhow!("Asks data not found in PlaceTakeOrder: {}", &asks_pubkey)
                        })?;
                    let asks = BookSide::try_from_slice(&asks_datum[8..])
                        .map_err(|e| anyhow!("Failed to parse asks: {}", e))?;
                    let asks_qty = asks.roots.iter().fold(0, |acc, x| acc + x.leaf_count)
                        + asks
                            .reserved_roots
                            .iter()
                            .fold(0, |acc, x| acc + x.leaf_count);
                    let market_base_vault = &part_dec.accounts[6];
                    let market_quote_vault = &part_dec.accounts[7];

                    let base_acc =
                        decoded_transaction.get_token_account_data_by_key(market_base_vault)?;
                    let quote_acc =
                        decoded_transaction.get_token_account_data_by_key(market_quote_vault)?;
                    let base_mint = base_acc.mint;
                    let quote_mint = quote_acc.mint;
                    let base_qty =
                        decoded_transaction.get_post_token_account_balance(market_base_vault)?;
                    let quote_qty =
                        decoded_transaction.get_post_token_account_balance(market_quote_vault)?;

                    // let clob_book = ClobBookSchema {
                    //     time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                    //     asks_pubkey: asks_pubkey.to_string(),
                    //     bids_pubkey: bids_pubkey.to_string(),
                    //     pubkey: market_pubkey.to_string(),
                    //     base_vault: market_base_vault.to_string(),
                    //     base_mint,
                    //     quote_vault: market_quote_vault.to_string(),
                    //     quote_mint,
                    //     quote_qty: quote_qty,
                    //     base_qty: base_qty,
                    //     asks_qty,
                    //     bids_qty,
                    // };
                    // schema.push(Schema::ClobBook(clob_book));
                }
                _ => continue,
            }
        }

        println!("log {:?}", decoded_transaction.get_logs());

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn openbook_v2_consume_events() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/openbook_v2/consume_events.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let mut schema = vec![];
        let parser = OpenbookV2;

        parser
            .invoke(&decoded_txn, &mut schema, cache.clone(), rpc)
            .await
            .unwrap();

        println!("schema {:?}", schema);

        assert_eq!(schema.len(), 1);
        // first event
        let first_event = schema.get(0).unwrap();
        match first_event {
            Schema::ClobFill(clob) => {
                assert_eq!(clob.base_qty, 27508.82);
                assert_eq!(clob.price, 0.0022);
                assert_eq!(clob.buy_side, true);
                assert_eq!(
                    clob.base_mint_pubkey,
                    "PRSMNsEPqhGVCH1TtWiJqPjJyh2cKrLostPZTNy1o5x"
                );
                assert_eq!(
                    clob.quote_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(
                    clob.taker_pubkey,
                    "benRLpbWCL8P8t51ufYt522419hGF5zif3CqgWGbEUm"
                );
                assert_eq!(
                    clob.maker_pubkey,
                    "4GmzR9Loo2MGsfR7g4QuCXvWa7YRQ8pcP5VBREaG3smc"
                );
                assert_eq!(clob.program_id, 1);
                assert_eq!(
                    clob.market_pubkey,
                    "G6veo6MpQXc9vbM6p3wcRYyBee2na1uuD9y6CT1ZRgjw"
                );
                assert_eq!(clob.referrer_pubkey, None);
            }
            _ => (),
        }
    }
}
