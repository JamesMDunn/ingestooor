use std::collections::HashMap;

use async_trait::async_trait;
use redis::{FromRedisValue, ToRedisArgs};

use crate::trait_defs::cache::CacheLike;

type SerializedRedisValue = Vec<Vec<u8>>;

/// This is a simple in-memory cache that should be used for testing
///
/// ### This does **NOT** respect TTLs and blocktimes, do not use this functionality in production!!!*
pub struct SimpleMemCache {
    cache: HashMap<String, SerializedRedisValue>,
}

#[async_trait]
impl CacheLike for SimpleMemCache {
    async fn new(_: String) -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    async fn get<V: FromRedisValue, K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<V, redis::RedisError> {
        let key = key.into();
        let value = self.cache.get(&key).cloned().unwrap_or_default();
        deserialize_redis_value(value)
    }

    async fn basic_set<
        V: ToRedisArgs + Send + Sync,
        K: ToRedisArgs + Into<String> + Send + Sync,
    >(
        &mut self,
        key: K,
        value: V,
        _: Option<u64>,
    ) -> Result<(), redis::RedisError> {
        let key = key.into();
        let value = serialize_redis_value(value);
        self.cache.insert(key, value);
        Ok(())
    }

    async fn set<V: ToRedisArgs + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        _: i64,
        _: Option<u64>,
    ) -> Result<(), redis::RedisError> {
        let key = key.to_owned();
        let value = serialize_redis_value(value);
        self.cache.insert(key, value);
        Ok(())
    }

    async fn get_or_set<V, F, Fut>(
        &mut self,
        key: &str,
        _: i64,
        _: Option<u64>,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: std::future::Future<Output = anyhow::Result<V>> + Send,
    {
        let key = key.to_owned();
        let value = self.cache.get(&key).cloned().unwrap_or_default();
        if value.is_empty() {
            let value = get_value_callback().await?;
            let value = serialize_redis_value(value);
            self.cache.insert(key, value.clone());
            return Ok(deserialize_redis_value(value)?);
        } else {
            return Ok(deserialize_redis_value(value)?);
        }
    }

    async fn get_or_set_basic<V, F, Fut>(
        &mut self,
        key: &str,
        _: Option<u64>,
        get_value_callback: F,
    ) -> anyhow::Result<V>
    where
        V: Clone + ToRedisArgs + FromRedisValue + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: std::future::Future<Output = anyhow::Result<V>> + Send,
    {
        let key = key.to_owned();
        let value = self.cache.get(&key).cloned().unwrap_or_default();
        if value.is_empty() {
            let value = get_value_callback().await?;
            let value = serialize_redis_value(value);
            self.cache.insert(key, value.clone());
            return Ok(deserialize_redis_value(value)?);
        } else {
            return Ok(deserialize_redis_value(value)?);
        }
    }

    async fn del<K: ToRedisArgs + Into<String> + Send + Sync>(
        &mut self,
        key: K,
    ) -> Result<(), redis::RedisError> {
        let key = key.into();
        self.cache.remove(&key);
        Ok(())
    }

    fn get_inner_cache(&mut self) -> Option<&mut redis::aio::Connection> {
        None
    }
}

// Serialize to put into cache
fn serialize_redis_value<V: ToRedisArgs>(v: V) -> Vec<Vec<u8>> {
    v.to_redis_args()
}

/// Deserialize from cache
///
/// This is most likely enough to at least use for testing, but it's not a full implementation
fn deserialize_redis_value<V: FromRedisValue>(ser: Vec<Vec<u8>>) -> Result<V, redis::RedisError> {
    let redis_lib_value: redis::Value = match ser.len() {
        0 => {
            // No byte arrays, should be a non-existant entry
            redis::Value::Nil
        }
        1 => {
            // 1, should be a single value
            redis::Value::Data(ser[0].clone())
        }
        _ => {
            // > 1, should be a Vec<T>
            redis::Value::Bulk(ser.iter().map(|v| redis::Value::Data(v.clone())).collect())
        }
    };

    V::from_redis_value(&redis_lib_value)
}

#[cfg(test)]
mod tests {
    use borsh::{BorshDeserialize, BorshSerialize};
    use solana_sdk::pubkey::Pubkey;

    use crate::utils::types::RedisValueBorshWrapper;

    use super::*;

    /// Checks if this SimpleMemCache can serialize and deserialize primitives, as well as our Borsh wrapper
    #[test]
    fn check_redis_ser_deser() {
        #[derive(BorshSerialize, BorshDeserialize, Debug, PartialEq, Eq, Clone)]
        struct TestBorsh {
            mint: Pubkey,
            amount: u64,
        }

        let value_num: u64 = 5;
        let value_option: Option<i32> = Some(5);
        let value_borsh = RedisValueBorshWrapper(TestBorsh {
            amount: 3,
            mint: Pubkey::new_unique(),
        });

        // Serialize all
        let ser_num = serialize_redis_value(value_num);
        let ser_option = serialize_redis_value(value_option);
        let ser_borsh = serialize_redis_value(value_borsh.clone());

        // Deserialize all
        let deser_num: u64 = deserialize_redis_value(ser_num).unwrap();
        let deser_option: Option<i32> = deserialize_redis_value(ser_option).unwrap();
        let deser_borsh: RedisValueBorshWrapper<TestBorsh> =
            deserialize_redis_value(ser_borsh).unwrap();

        // Check
        assert_eq!(value_num, deser_num, "Could not deserialize u64");
        assert_eq!(
            value_option, deser_option,
            "Could not deserialize Option<i32>"
        );
        assert_eq!(
            value_borsh, deser_borsh,
            "Could not deserialize Borsh wrapper"
        );
    }
}
