use std::collections::HashMap;

use crate::cache::CacheLike;
use anyhow::Result;
use async_trait::async_trait;
use redis::{FromRedisValue, ToRedisArgs};
use solana_sdk::pubkey::Pubkey;
use spl_token::state::Mint;
use step_ingestooor_sdk::{
    rpc::RpcInstance, trait_defs::transaction::TransactionLike,
    utils::util_fns::unpack_mint_any_size,
};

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
    use step_ingestooor_sdk::utils::types::RedisValueBorshWrapper;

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
