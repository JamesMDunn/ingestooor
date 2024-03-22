use std::future::Future;

use async_trait::async_trait;

use redis::{FromRedisValue, RedisError, ToRedisArgs};

#[async_trait]
pub trait CacheLike: Send {
    async fn new(redis_url: String) -> Self;

    async fn get<V: FromRedisValue, K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, RedisError>;

    async fn basic_set<V: ToRedisArgs + Send + Sync, K: ToRedisArgs + Into<String> + Send + Sync>(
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

    async fn del<K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<(), RedisError>;
}
