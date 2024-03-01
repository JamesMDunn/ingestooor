use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};
use chrono::NaiveDateTime;
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_sdk::{
    cache::CacheInstance,
    rpc::RpcInstance,
    schema::{ClobFillSchema, Schema},
    transaction::TransactionLike,
    utils::{
        events::get_program_events_from_logs, types::RedisValueBorshWrapper,
        util_fns::get_mint_decimals,
    },
};

pub struct Openbook;

pub const OPENBOOK_PROGRAM: &str = "srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX";
#[derive(BorshDeserialize, BorshSerialize, Clone, Debug)]
pub struct OBMarket {
    what: [u8; 5],
    pub account_flags: u64,
    pub own_address: Pubkey,
    pub vault_signer_nonce: u64,
    pub base_mint: Pubkey,
    pub quote_mint: Pubkey,
    pub base_vault: Pubkey,
    pub base_deposits_total: u64,
    pub base_fees_accrued: u64,
    pub quote_vault: Pubkey,
    pub quote_deposits_total: u64,
    pub quote_fees_accrued: u64,
    pub quote_dust_threshold: u64,
    pub request_queue: Pubkey,
    pub event_queue: Pubkey,
    pub bids: Pubkey,
    pub asks: Pubkey,
    pub base_lot_size: u64,
    pub quote_lot_size: u64,
    pub fee_rate_bps: u64,
}

const MARKET_LEN: usize = 5 + 8 * 10 + 32 * 9;

#[derive(BorshDeserialize, BorshSerialize, Clone, Debug)]
pub struct OBFillEvent {
    discriminator: [u8; 8],
    pub market: Pubkey,
    pub open_orders: Pubkey,
    pub open_orders_owner: Pubkey,
    pub bid: bool,
    pub maker: bool,
    pub native_quantity_paid: u64,
    pub native_quantity_received: u64,
    pub native_fee_or_rebate: u64,
    pub order_id: u128,
    pub owner_slot: u8,
    pub fee_tier: u8,
    pub client_order_id: Option<u64>,
    pub referrer_rebate: Option<u64>,
}

type OBFillEventPairs = Vec<(OBFillEvent, OBFillEvent)>;

#[async_trait]
impl crate::TransactionParserTrait for Openbook {
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            OPENBOOK_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<step_ingestooor_sdk::schema::Schema>,
        cache: step_ingestooor_sdk::cache::CacheInstance,
        connection: RpcInstance,
    ) -> Result<()> {
        let events = get_program_events_from_logs(decoded_transaction.get_logs(), OPENBOOK_PROGRAM)
            .iter()
            .filter_map(|e| OBFillEvent::try_from_slice(e).ok())
            .collect::<Vec<OBFillEvent>>();
        let pairs = Openbook::get_buy_sell_pairs(events, cache.clone()).await?;

        let mut cache = cache.lock().await;
        for (buy, sell) in pairs {
            let taker = (if buy.maker {
                sell.open_orders_owner
            } else {
                buy.open_orders_owner
            })
            .to_string();
            let maker = (if buy.maker {
                buy.open_orders_owner
            } else {
                sell.open_orders_owner
            })
            .to_string();

            let market_key = buy.market.to_string();
            let market_cache_key = format!("openbook:market:{}", market_key);
            let market: OBMarket = cache
                .get_or_set(
                    &market_cache_key,
                    decoded_transaction.get_block_time(),
                    || async {
                        let market_data = decoded_transaction
                            .get_account_data_after(&market_key)?
                            .ok_or_else(|| anyhow!("Market data not found: {}", market_key))?;
                        let market_slice = &market_data[..];
                        Ok(RedisValueBorshWrapper(OBMarket::try_from_slice(
                            &market_slice[..MARKET_LEN],
                        )?))
                    },
                )
                .await?
                .0;

            let base_mint = market.base_mint;
            let quote_mint = market.quote_mint;
            let base_decimals = get_mint_decimals(&base_mint, &mut cache, &connection).await?;
            let quote_decimals = get_mint_decimals(&quote_mint, &mut cache, &connection).await?;

            let base_divisor = 10u64.pow(base_decimals as u32) as f64;
            let quote_divisor = 10u64.pow(quote_decimals as u32) as f64;

            let size = buy.native_quantity_received as f64 / base_divisor;
            let native_paid_before_fees = if buy.maker {
                buy.native_quantity_paid + buy.native_fee_or_rebate
            } else {
                buy.native_quantity_paid - buy.native_fee_or_rebate
            };
            let price = native_paid_before_fees as f64 / quote_divisor / size;
            let taker_fee_native = if buy.maker {
                sell.native_fee_or_rebate
            } else {
                buy.native_fee_or_rebate
            };
            let taker_fee = taker_fee_native as f64 / quote_divisor;
            let maker_fee_native = -(if buy.maker {
                buy.native_fee_or_rebate as i128
            } else {
                sell.native_fee_or_rebate as i128
            });
            let maker_fee = maker_fee_native as f64 / quote_divisor;
            let referrer_fee_native = if buy.maker {
                buy.referrer_rebate.unwrap_or(0)
            } else {
                sell.referrer_rebate.unwrap_or(0)
            };
            let referrer_fee = referrer_fee_native as f64 / quote_divisor;

            schema.push(Schema::ClobFill(ClobFillSchema {
                program_id: 2,
                market_pubkey: market_key,
                base_mint_pubkey: base_mint.to_string(),
                quote_mint_pubkey: quote_mint.to_string(),
                taker_pubkey: taker,
                maker_pubkey: maker,
                buy_side: buy.maker,
                base_qty: size,
                price,
                taker_fee,
                maker_fee,
                referrer_pubkey: None,
                referral_fee: referrer_fee,
                time: NaiveDateTime::from_timestamp_opt(decoded_transaction.get_block_time(), 0)
                    .ok_or(anyhow!(
                        "invalid block time {}",
                        decoded_transaction.get_signature()
                    ))?,
            }))
        }

        Ok(())
    }
}

impl Openbook {
    // Not taking a MutexGuard here because it is possible to not even need the cache
    pub async fn get_buy_sell_pairs(
        events: Vec<OBFillEvent>,
        cache: CacheInstance,
    ) -> Result<OBFillEventPairs> {
        let mut events = events;
        let mut curr_len = events.len();
        let mut pairs = vec![];
        loop {
            let mut idxs_to_remove = vec![];
            for (idx, this_event) in events.iter().enumerate() {
                let mut other_event: Option<OBFillEvent> = None;

                let this_idx = idx;
                let other_side_idx = events.iter().skip(idx + 1).position(|e| {
                    let is_different_side = e.bid != this_event.bid;
                    let is_different_maker = e.maker != this_event.maker;
                    let is_same_market = e.market == this_event.market;
                    let matching_amounts = if e.bid {
                        e.native_quantity_received == this_event.native_quantity_paid
                    } else {
                        e.native_quantity_paid == this_event.native_quantity_received
                    };
                    is_different_side && is_different_maker && is_same_market && matching_amounts
                });

                if let Some(other_side_idx) = other_side_idx {
                    // Found the other side of the trade
                    other_event = Some(events[other_side_idx].clone());
                } else {
                    let mut cache_lock = cache.lock().await;
                    let market = this_event.market.to_string();
                    let maker_taker = if this_event.maker { "taker" } else { "maker" };
                    let side = if this_event.bid { "ask" } else { "bid" };
                    let qty = if this_event.bid {
                        this_event.native_quantity_received
                    } else {
                        this_event.native_quantity_paid
                    };
                    let other_side_cache_key =
                        format!("openbook:fill:{market}:{maker_taker}:{side}:{qty}");
                    let wrapped: Option<RedisValueBorshWrapper<OBFillEvent>> =
                        cache_lock.get(&other_side_cache_key).await?;
                    if let Some(wrapped) = wrapped {
                        other_event = Some(wrapped.0);
                        // delete from cache
                        cache_lock.del(&other_side_cache_key).await?;
                    } else {
                        // New cache key, but flipped to our side
                        let market = this_event.market.to_string();
                        let maker_taker = if this_event.maker { "maker" } else { "taker" };
                        let side = if this_event.bid { "bid" } else { "ask" };
                        // Same qty
                        let this_side_cache_key =
                            format!("openbook:fill:{market}:{maker_taker}:{side}:{qty}");
                        // store in cache
                        cache_lock
                            .basic_set(
                                &this_side_cache_key,
                                RedisValueBorshWrapper((*this_event).clone()),
                            )
                            .await?;
                    }
                }

                if let Some(other_event) = other_event {
                    pairs.push((this_event.clone(), other_event));
                    idxs_to_remove.push(this_idx);
                    if let Some(other_side_idx) = other_side_idx {
                        idxs_to_remove.push(other_side_idx);
                    }
                }
            }
            // Create new vec of events with all idxs in the list removed
            let mut new_events = vec![];
            for (idx, event) in events.iter().enumerate() {
                if !idxs_to_remove.contains(&idx) {
                    new_events.push(event.clone());
                }
            }

            events = new_events;
            if events.len() == curr_len {
                // Did not reduce in size, so no new pairs found, we are done
                return Ok(pairs);
            }

            curr_len = events.len();
        }
    }
}
