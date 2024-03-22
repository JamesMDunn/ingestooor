use std::{future::Future, sync::Arc};

use async_trait::async_trait;
use log::{debug, warn};
use redis::{AsyncCommands, Client, FromRedisValue, RedisError, ToRedisArgs};

pub type CacheInstance = Arc<tokio::sync::Mutex<CacheManager>>;

#[async_trait]
pub trait CacheLike {
    async fn new(redis_url: String) -> Self;

    async fn get<V: FromRedisValue, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError>;

    async fn basic_set<V: ToRedisArgs + Send + Sync, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
        value: V,
        ttl: Option<u64>,
    ) -> Result<(), RedisError>;

    async fn set<V: ToRedisArgs + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        associated_blocktime: i64,
        ttl: Option<u64>,
    ) -> Result<(), RedisError>;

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

    async fn del<K: ToRedisArgs + Send + Sync>(&mut self, key: K) -> Result<(), RedisError>;
}

pub struct CacheManager {
    cache: redis::aio::Connection,
}

#[async_trait]
impl CacheLike for CacheManager {
    async fn new(redis_url: String) -> Self {
        let client = Client::open(redis_url).unwrap();
        let cache = client.get_tokio_connection().await.unwrap();
        Self { cache }
    }

    async fn get<V: FromRedisValue, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError> {
        self.cache.get(key).await
    }

    /// Set a value in the cache
    ///
    /// Set ttl to None to disable expiration
    async fn basic_set<V: ToRedisArgs + Send + Sync, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
        value: V,
        ttl: Option<u64>,
    ) -> Result<(), RedisError> {
        let mut pipe = redis::pipe();
        pipe.atomic().set(&key, value).ignore();
        if let Some(ttl) = ttl {
            let ttl_converted = ttl
                .try_into()
                .unwrap_or_else(|_| panic!("TTL is wayyy to high: {ttl} seconds"));

            pipe.expire(&key, ttl_converted).ignore();
        }

        pipe.query_async(&mut self.cache).await
    }

    /// Set a value in the cache, if the cache is newer than the blocktime, don't insert
    ///
    /// Set ttl to None to disable expiration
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
                warn!("Cache is newer than the blocktime, not inserting");
                return Ok(());
            }
        }
        debug!("Inserting into cache");

        let mut redis_cmd_pipe = redis::pipe();

        // Do normal sets, then check ttl to set expiry
        redis_cmd_pipe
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
            redis_cmd_pipe.expire(key, ttl_converted).ignore();
            redis_cmd_pipe.expire(&time_key, ttl_converted).ignore();
        }

        redis_cmd_pipe.query_async(&mut self.cache).await
    }

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    ///
    /// This is checked using the associated blocktime, see [CacheManager::set] for more information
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

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    ///
    /// This does not use the associated blocktime, see [CacheManager::basic_set] for more information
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

    async fn del<K: ToRedisArgs + Send + Sync>(&mut self, key: K) -> Result<(), RedisError> {
        self.cache.del(key).await
    }
}
