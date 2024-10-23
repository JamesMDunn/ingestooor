use std::{
    future::Future,
    sync::{Arc, Mutex},
};

use anyhow::Result;
use async_trait::async_trait;

use redis::{FromRedisValue, RedisError, ToRedisArgs};
use solana_sdk::pubkey::Pubkey;
use spl_token::state::Mint;
use step_ingestooor_sdk::{rpc::RpcInstance, trait_defs::transaction::TransactionLike};

#[async_trait]
pub trait CacheLike: Send {
    async fn new(redis_url: String) -> Self;

    async fn get<V: FromRedisValue, K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError>;

    /// Set a value in the cache
    ///
    /// Set ttl to None to disable expiration
    async fn basic_set<V: ToRedisArgs + Send + Sync, K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
        value: V,
        ttl: Option<u64>,
    ) -> Result<(), RedisError>;

    /// Set a value in the cache, if the cache blocktime is newer than the item blocktime,
    /// it will not insert
    ///
    /// Set ttl to None to disable expiration
    async fn set<V: ToRedisArgs + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        associated_blocktime: i64,
        ttl: Option<u64>,
    ) -> Result<(), RedisError>;

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    ///
    /// This is checked using the associated blocktime, see [crate::structs::cache_manager::CacheManager::set] for more information
    ///
    /// Set ttl to None to disable expiration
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
        Fut: Future<Output = anyhow::Result<V>> + Send;

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    ///
    /// This does not use the associated blocktime, see [crate::structs::cache_manager::CacheManager::basic_set] for more information
    ///
    /// Set ttl to None to disable expiration
    async fn get_or_set_basic<V, F, Fut>(
        &mut self,
        key: &str,
        ttl: Option<u64>,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = anyhow::Result<V>> + Send;

    async fn del<K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<(), RedisError>;

    /// If your cache type does not use a redis connection, return None
    fn get_inner_cache(&mut self) -> Option<&mut redis::aio::Connection>;

    async fn get_mint(&mut self, mint: &Pubkey, rpc_client: &RpcInstance) -> Result<Mint>;

    async fn get_post_lp_mint_supply_with_cache(
        &mut self,
        decoded_transaction: &impl TransactionLike,
        supply_cache_key: &str,
        mint: &str,
    ) -> Option<u64>;
}
