use std::{future::Future, sync::Arc};

use crate::cache::CacheLike;
use anyhow::Result;
use async_trait::async_trait;
use log::{debug, warn};
use redis::{AsyncCommands, Client, FromRedisValue, RedisError, ToRedisArgs};
use solana_sdk::pubkey::Pubkey;
use spl_token::state::Mint;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::{decoded_transaction, utils::util_fns::unpack_mint_any_size};

pub type CacheInstance = Arc<tokio::sync::Mutex<CacheManager>>;

pub struct CacheManager {
    cache: redis::aio::Connection,
}

#[async_trait]
impl CacheLike for CacheManager {
    #[inline]
    async fn new(redis_url: String) -> Self {
        let client = Client::open(redis_url).unwrap();
        let cache = client.get_tokio_connection().await.unwrap();
        Self { cache }
    }

    #[inline]
    async fn get<V: FromRedisValue, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError> {
        self.cache.get(key).await
    }

    #[inline]
    async fn basic_set<
        V: ToRedisArgs + Send + Sync,
        K: ToRedisArgs + Into<String> + Send + Sync,
    >(
        &mut self,
        key: K,
        value: V,
        ttl: Option<u64>,
    ) -> Result<(), RedisError> {
        let mut cmd_pipe = redis::pipe();
        cmd_pipe.atomic().set(&key, value).ignore();
        if let Some(ttl) = ttl {
            let ttl_converted = ttl
                .try_into()
                .unwrap_or_else(|_| panic!("TTL is wayyy to high: {ttl} seconds"));

            cmd_pipe.expire(&key, ttl_converted).ignore();
        }

        cmd_pipe.query_async(&mut self.cache).await
    }

    #[inline]
    async fn set<V: ToRedisArgs + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        associated_blocktime: i64,
        ttl: Option<u64>,
    ) -> Result<(), RedisError> {
        let time_key = key.to_owned() + ":time";
        let time_val: Option<i64> = self.cache.get(&time_key).await?;
        if let Some(time_val) = time_val {
            if time_val > associated_blocktime {
                // Don't insert, the cache is newer
                warn!("Cache entry for {key} is newer than the blocktime, not inserting");
                return Ok(());
            }
        }
        debug!("Inserting into cache");

        let mut cmd_pipe = redis::pipe();

        // Do normal sets, then check ttl to set expiry
        cmd_pipe
            .atomic()
            .set(key, value)
            .ignore()
            .set(&time_key, associated_blocktime)
            .ignore();

        if let Some(ttl) = ttl {
            // Set expirations for both the value and the time if ttl is set
            let ttl_converted = ttl
                .try_into()
                .unwrap_or_else(|_| panic!("TTL is wayyy to high: {ttl} seconds"));
            cmd_pipe.expire(key, ttl_converted).ignore();
            cmd_pipe.expire(&time_key, ttl_converted).ignore();
        }

        cmd_pipe.query_async(&mut self.cache).await
    }

    #[inline]
    async fn get_or_set<V, F, Fut>(
        &mut self,
        key: &str,
        associated_blocktime: i64,
        ttl: Option<u64>,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = anyhow::Result<V>> + Send,
    {
        let value: Option<V> = self.cache.get(key).await?;
        if let Some(value) = value {
            Ok(value)
        } else {
            let value = get_value_callback().await?;
            self.set(key, value.clone(), associated_blocktime, ttl)
                .await?;
            Ok(value)
        }
    }

    #[inline]
    async fn get_or_set_basic<V, F, Fut>(
        &mut self,
        key: &str,
        ttl: Option<u64>,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = anyhow::Result<V>> + Send,
    {
        let value: Option<V> = self.cache.get(key).await?;
        if let Some(value) = value {
            Ok(value)
        } else {
            let value = get_value_callback().await?;
            self.basic_set(key, value.clone(), ttl).await?;
            Ok(value)
        }
    }

    #[inline]
    async fn del<K: ToRedisArgs + Send + Sync>(&mut self, key: K) -> Result<(), RedisError> {
        self.cache.del(key).await
    }

    #[inline]
    fn get_inner_cache(&mut self) -> Option<&mut redis::aio::Connection> {
        Some(&mut self.cache)
    }

    #[inline]
    async fn get_mint(&mut self, mint: &Pubkey, rpc_client: &RpcInstance) -> Result<Mint> {
        let cache_key = format!("common:mint:{mint}:object");
        let ttl = None;
        let mint_data: Vec<u8> = self
            .get_or_set_basic(&cache_key, ttl, || async {
                let mint_data = rpc_client.get_account_data(mint).await?;
                Ok(mint_data)
            })
            .await?;
        let mint_acct = unpack_mint_any_size(&mint_data)?;
        Ok(mint_acct)
    }

    /// Get supply of LP mint, but it might not be in this txn. If not, grab from cache.
    #[inline]
    async fn get_post_lp_mint_supply_with_cache(
        &mut self,
        decoded_transaction: &impl TransactionLike,
        supply_cache_key: &str,
        mint: &str,
    ) -> Option<u64> {
        // let supply_from_accts = decoded_transaction
        //     .get_account_data_after(mint)
        //     .ok()
        //     .flatten()
        //     .and_then(|bytes| {
        //         bytes
        //             .get(36..44)
        //             .map(|b| b.try_into())
        //             .transpose()
        //             .ok()
        //             .flatten()
        //             .map(u64::from_le_bytes)
        //     });

        // let mut cache = self.lock();

        // match supply_from_accts {
        //     Some(supply) => {
        //         // Cache the supply since we've found it in this txn
        //         cache
        //             .set(
        //                 supply_cache_key,
        //                 supply,
        //                 self.get_block_time().and_utc().timestamp(),
        //                 None,
        //             )
        //             .await
        //             .ok();
        //         Some(supply)
        //     }
        //     None => cache
        //         .get::<Option<u64>, &str>(supply_cache_key)
        //         .await
        //         .inspect_err(|e| log::error!("{e}"))
        //         .ok()
        //         .flatten(),
        // }
        Some(0)
    }
}
