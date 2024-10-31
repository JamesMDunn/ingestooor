use crate::cache::CacheLike;
use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::NaiveDateTime;
use deadpool_postgres::tokio_postgres::types::ToSql;
use deadpool_postgres::Config;
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;

/// Simple in-memory cache for testing
///
/// Note: This implementation does NOT respect time constraints and should only be used for testing
pub struct SimpleMemCache {
    cache: HashMap<String, String>,
}

#[async_trait]
impl CacheLike for SimpleMemCache {
    async fn new(_: Option<Config>) -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    async fn get<'a, V, K>(
        &'a mut self,
        key: K,
        reference_time: Option<NaiveDateTime>,
        max_age_seconds: Option<u64>,
    ) -> Result<V>
    where
        V: DeserializeOwned + Send,
        K: ToSql + Into<String> + Send + Sync,
    {
        let key = key.into();
        let value = self
            .cache
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("No value found for key: {}", key))?;

        serde_json::from_str(value).context("Failed to deserialize value")
    }

    async fn basic_set<V: Serialize + Send + Sync>(
        &mut self,
        key: String,
        value: V,
        reference_time: NaiveDateTime,
    ) -> Result<()> {
        let value = serde_json::to_string(&value)?;
        self.cache.insert(key, value);
        Ok(())
    }

    async fn set<V: Serialize + Send + Sync>(
        &mut self,
        key: &str,
        value: V,
        as_of: NaiveDateTime,
        max_age: Option<u64>,
    ) -> Result<()> {
        let value = serde_json::to_string(&value)?;
        self.cache.insert(key.to_string(), value);
        Ok(())
    }

    async fn get_or_set<V, F, Fut>(
        &mut self,
        key: &str,
        reference_time: NaiveDateTime,
        max_age_seconds: Option<u64>,
        get_value_callback: F,
    ) -> Result<V>
    where
        V: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: std::future::Future<Output = Result<V>> + Send,
    {
        match self
            .get::<V, &str>(key, Some(reference_time), max_age_seconds)
            .await
        {
            Ok(value) => Ok(value),
            Err(_) => {
                let value = get_value_callback().await?;
                self.set(key, &value, reference_time, max_age_seconds)
                    .await?;
                Ok(value)
            }
        }
    }

    async fn get_or_set_basic<V, F, Fut>(
        &mut self,
        key: &str,
        reference_time: NaiveDateTime,
        get_value_callback: F,
    ) -> Result<V>
    where
        V: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: std::future::Future<Output = Result<V>> + Send,
    {
        match self.get::<V, &str>(key, None, None).await {
            Ok(value) => Ok(value),
            Err(_) => {
                let value = get_value_callback().await?;
                self.basic_set(key.to_string(), &value, reference_time)
                    .await?;
                Ok(value)
            }
        }
    }

    async fn del<K: Into<String> + Send + Sync>(&mut self, key: K) -> Result<()> {
        self.cache.remove(&key.into());
        Ok(())
    }

    async fn get_mint_decimals(&mut self, mint: &String) -> Result<u64> {
        // For testing, return a default value
        Ok(9)
    }

    async fn get_supply(
        &mut self,
        mint: &String,
        reference_time: NaiveDateTime,
    ) -> Result<Option<u64>> {
        // For testing, return a default value
        Ok(Some(1_000_000))
    }

    async fn get_token_account_balance(
        &mut self,
        token_account: &String,
        reference_time: NaiveDateTime,
    ) -> Result<Option<u64>> {
        // For testing, return a default value
        Ok(Some(100_000))
    }

    async fn get_post_lp_mint_supply_with_cache(
        &mut self,
        decoded_transaction: &impl TransactionLike,
        supply_cache_key: &str,
        mint: &str,
    ) -> Option<u64> {
        // For testing, return a default value
        Some(500_000)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use chrono::Utc;
    use tokio::sync::Mutex;

    #[tokio::test]
    async fn test_basic_operations() {
        let config = Config::new();
        let cache = Arc::new(Mutex::new(SimpleMemCache::new(None).await));
        let mut cache = SimpleMemCache::new(None).await;
        let now = Utc::now().naive_utc();

        // Test basic set and get
        cache
            .basic_set("test_key".to_string(), "test_value", now)
            .await
            .unwrap();
        let value: String = cache.get("test_key", None, None).await.unwrap();
        assert_eq!(value, "test_value");

        // Test deletion
        cache.del("test_key").await.unwrap();
        let result: Result<String> = cache.get("test_key", None, None).await;
        assert!(result.is_err());
    }
}
