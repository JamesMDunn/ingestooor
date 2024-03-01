use std::{future::Future, sync::Arc};

use log::{debug, warn};
use redis::{AsyncCommands, Client, FromRedisValue, RedisError, ToRedisArgs};

pub type CacheInstance = Arc<tokio::sync::Mutex<CacheManager>>;

pub struct CacheManager {
    cache: redis::aio::Connection,
}

impl CacheManager {
    pub async fn new(redis_url: String) -> Self {
        let client = Client::open(redis_url).unwrap();
        let cache = client.get_tokio_connection().await.unwrap();
        Self { cache }
    }

    pub async fn get<V: FromRedisValue, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError> {
        self.cache.get(key).await
    }

    pub async fn basic_set<V: ToRedisArgs + Send + Sync, K: ToRedisArgs + Send + Sync>(
        &mut self,
        key: K,
        value: V,
    ) -> Result<(), RedisError> {
        self.cache.set(key, value).await
    }

    pub async fn set<V: ToRedisArgs + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        associated_blocktime: i64,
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
        redis::cmd("MSET")
            .arg(key)
            .arg(value)
            .arg(time_key)
            .arg(associated_blocktime)
            .query_async(&mut self.cache)
            .await
    }

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    ///
    /// This is checked using the associated blocktime, see [CacheManager::set] for more information
    pub async fn get_or_set<V, F, Fut>(
        &mut self,
        key: &str,
        associated_blocktime: i64,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut,
        Fut: Future<Output = anyhow::Result<V>>,
    {
        let value: Option<V> = self.cache.get(key).await?;
        if let Some(value) = value {
            Ok(value)
        } else {
            let value = get_value_callback().await?;
            self.set(key, value.clone(), associated_blocktime).await?;
            Ok(value)
        }
    }

    /// Get a value from the cache, if it doesn't exist, call the callback and set the value using the result
    pub async fn get_or_set_basic<V, F, Fut>(
        &mut self,
        key: &str,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut,
        Fut: Future<Output = anyhow::Result<V>>,
    {
        let value: Option<V> = self.cache.get(key).await?;
        if let Some(value) = value {
            Ok(value)
        } else {
            let value = get_value_callback().await?;
            self.basic_set(key, value.clone()).await?;
            Ok(value)
        }
    }

    pub async fn del<K: ToRedisArgs + Send + Sync>(&mut self, key: K) -> Result<(), RedisError> {
        self.cache.del(key).await
    }
}
