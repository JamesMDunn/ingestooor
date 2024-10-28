use std::{future::Future, sync::Arc};

use async_trait::async_trait;
use log::{debug, warn};
use redis::{AsyncCommands, Client, FromRedisValue, RedisError, ToRedisArgs};

use crate::trait_defs::cache::CacheLike;

pub type CacheInstance = Arc<tokio::sync::Mutex<CacheManager>>;

pub struct CacheManager {
    cache: redis::aio::Connection,
}

#[async_trait]
impl CacheLike for CacheManager {
    #[inline]
    async fn new(redis_url: String) -> Self {
        let client = Client::open(redis_url).expect("Invalid Redis URL");
        let cache = client
            .get_tokio_connection()
            .await
            .expect("Failed to connect to Redis");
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
}
