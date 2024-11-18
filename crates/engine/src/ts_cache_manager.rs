use std::time::Duration;
use std::{future::Future, sync::Arc};

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::NaiveDateTime;
use deadpool_postgres::tokio_postgres::types::ToSql;
use deadpool_postgres::tokio_postgres::NoTls;
use deadpool_postgres::Runtime;
use deadpool_postgres::{Config, GenericClient};
use log::debug;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::de::DeserializeOwned;
use serde::Serialize;
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use tokio::time;

use crate::ts_cache_sql::CacheSql;
pub type CacheInstance = Arc<TsCacheManager>;

const MAX_QUERY_SECONDS: Duration = Duration::from_secs(2);

pub struct TsCacheManager {
    pg: deadpool_postgres::Pool,
}

#[async_trait]
impl TimeSeriesCacheLike for TsCacheManager {
    #[inline]
    async fn new(config: Option<Config>) -> Self {
        match config {
            Some(config) => {
                let pg = config
                    .create_pool(Some(Runtime::Tokio1), NoTls)
                    .expect("expected to create pg pool");
                Self { pg }
            }
            None => panic!("No config provided to TsCacheManager"),
        }
    }

    /// Get a value from the cache with optional time constraints
    ///
    /// Use cases:
    /// - Permanent mappings (e.g. open orders -> owner):
    ///     max_age = None, reference_time = None
    /// - Time-series lookups (e.g. token supply):
    ///     max_age = None, reference_time = Some(block_time)
    /// - Temporary matches (e.g. OpenBook fills):
    ///     max_age = Some(5), reference_time = Some(current_time)
    async fn get<'a, V, K>(
        &self,
        key: K,
        reference_time: Option<NaiveDateTime>,
        max_age_seconds: Option<u64>,
    ) -> Result<V>
    where
        V: serde::de::DeserializeOwned + Send,
        K: ToSql + Into<String> + Send + Sync,
    {
        let key_str = key.into();
        debug!(
            "Cache lookup for key: {}, max_age: {:?}, ref_time: {:?}",
            key_str, max_age_seconds, reference_time
        );

        // Construct query based on the presence of `max_age_seconds` and `reference_time`
        let query = match (max_age_seconds, reference_time) {
            (Some(max_age), Some(_)) => CacheSql::get_with_max_age_and_ref_time(max_age),
            (None, Some(_)) => CacheSql::GET_WITH_REF_TIME.to_string(),
            (None, None) => CacheSql::GET_LATEST.to_string(),
            _ => unreachable!(),
        };

        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        // Execute the query with appropriate parameters
        let row = match reference_time {
            Some(ref_time) if max_age_seconds.is_some() => {
                time::timeout(
                    MAX_QUERY_SECONDS,
                    connection.query_opt(&query, &[&key_str, &ref_time]),
                )
                .await??
            }
            Some(ref_time) => {
                time::timeout(
                    MAX_QUERY_SECONDS,
                    connection.query_opt(&query, &[&key_str, &ref_time]),
                )
                .await??
            }
            None => {
                time::timeout(MAX_QUERY_SECONDS, connection.query_opt(&query, &[&key_str]))
                    .await??
            }
        };

        let row = row.ok_or_else(|| anyhow!("No value found for key: {}", key_str))?;
        let value_str: String = row.get(0);
        let value: V = serde_json::from_str(&value_str)
            .with_context(|| format!("Failed to deserialize value for key: {}", key_str))?;

        debug!("Cache hit for key: {}", key_str);
        Ok(value)
    }

    /// Set a value in the cache
    ///
    /// Set ttl to None to disable expiration (for permanent mappings)
    async fn basic_set<V: Serialize + Send + Sync>(
        &self,
        key: String,
        value: V,
        reference_time: NaiveDateTime,
    ) -> Result<()> {
        let value_str = serde_json::to_string(&value).context("Failed to serialize value")?;
        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        let query = CacheSql::BASIC_SET;
        time::timeout(
            MAX_QUERY_SECONDS,
            connection.execute(query, &[&key, &value_str, &reference_time]),
        )
        .await??;

        debug!("Cache set for key: {}", key);
        Ok(())
    }

    /// Set a value in the cache with a timestamp
    ///
    /// Will not overwrite values with newer timestamps
    async fn set<V: Serialize + Send + Sync>(
        &self,
        key: &str,
        value: V,
        as_of: NaiveDateTime,
        _max_age: Option<u64>, // Ignored for Postgres implementation
    ) -> Result<()> {
        let value_str = serde_json::to_string(&value).context("Failed to serialize value")?;
        let connection = self.pg.get().await.context("Failed to get pg connection")?;

        let query = CacheSql::SET_WITH_AS_OF;

        time::timeout(
            MAX_QUERY_SECONDS,
            connection.execute(query, &[&key, &value_str, &as_of]),
        )
        .await??;

        debug!("Cache set for key: {} at time: {}", key, as_of);
        Ok(())
    }

    /// Get or set a value in the cache with a timestamp
    /// Used for caching on-chain state at specific times (like OpenBook market state)
    #[inline]
    async fn get_or_set<V, F, Fut>(
        &self,
        key: &str,
        reference_time: NaiveDateTime,
        max_age_seconds: Option<u64>,
        get_value_callback: F,
    ) -> Result<V>
    where
        V: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<V>> + Send,
    {
        // Try to get the value first
        match self
            .get::<V, &str>(key, Some(reference_time), max_age_seconds)
            .await
        {
            Ok(value) => {
                debug!("Cache hit for key: {} at time {}", key, reference_time);
                Ok(value)
            }
            Err(_) => {
                // If not found, call the callback to get the value
                debug!(
                    "Cache miss for key: {} at time {}, fetching value",
                    key, reference_time
                );
                let value = get_value_callback().await?;
                // Store the value with the timestamp
                self.set(key, &value, reference_time, None).await?;
                debug!(
                    "Cached new value for key: {} at time {}",
                    key, reference_time
                );
                Ok(value)
            }
        }
    }

    #[inline]
    async fn get_or_set_basic<V, F, Fut>(
        &self,
        key: &str,
        reference_time: NaiveDateTime,
        get_value_callback: F,
    ) -> Result<V>
    where
        V: Serialize + DeserializeOwned + Send + Sync,
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<V>> + Send,
    {
        // Try to get the value first (no time constraints for basic)
        match self.get::<V, &str>(key, None, None).await {
            Ok(value) => {
                debug!("Cache hit for key: {}", key);
                Ok(value)
            }
            Err(_) => {
                // If not found, call the callback to get the value
                debug!("Cache miss for key: {}, fetching value", key);
                let value = get_value_callback().await?;
                // Store the value in cache as a permanent mapping
                self.basic_set(key.to_string(), &value, reference_time)
                    .await?;
                debug!("Cached new value for key: {}", key);
                Ok(value)
            }
        }
    }

    #[inline]
    async fn del<K: Into<String> + Send + Sync>(&self, key: K) -> Result<()> {
        let key_str = key.into();
        debug!("Deleting cache entry for key: {}", key_str);
        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        let query = CacheSql::DEL;
        time::timeout(MAX_QUERY_SECONDS, connection.execute(query, &[&key_str])).await??;
        debug!("Deleted cache entry for key: {}", key_str);
        Ok(())
    }

    #[inline]
    async fn get_mint_decimals(&self, mint: &str) -> Result<u64> {
        let query = CacheSql::GET_MINT_DECIMALS;
        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        let row = time::timeout(MAX_QUERY_SECONDS, connection.query_opt(query, &[&mint])).await??;
        if let Some(row) = row {
            let decimals: i16 = row.get(0);
            let decimals = if decimals >= 0 {
                decimals as u64
            } else {
                return Err(anyhow!("Decimals cannot be negative"));
            };
            debug!("Found decimals {} for mint: {}", decimals, mint);
            Ok(decimals)
        } else {
            Err(anyhow!("No decimals found for mint: {}", mint))
        }
    }

    #[inline]
    async fn get_supply(&self, mint: &str, reference_time: NaiveDateTime) -> Result<Option<u64>> {
        debug!(
            "Looking up supply for mint: {} at time: {}",
            mint, reference_time
        );

        let query = CacheSql::GET_SUPPLY;

        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        let row = time::timeout(
            MAX_QUERY_SECONDS,
            connection.query_opt(query, &[&mint.to_string(), &reference_time]),
        )
        .await
        .with_context(|| format!("Query timeout for mint supply: {}", mint))??;

        if let Some(row) = row {
            let supply: Decimal = row.get(0);
            let supply = supply.to_u64().context("Supply exceeds u64 max value")?;
            debug!("Found supply {} for mint: {}", supply, mint);
            Ok(Some(supply))
        } else {
            debug!("No supply found for mint: {}", mint);
            Ok(None)
        }
    }

    #[inline]
    async fn get_token_account_balance(
        &self,
        token_account: &str,
        reference_time: NaiveDateTime,
    ) -> Result<Option<u64>> {
        debug!(
            "Looking up balance for account: {} at time: {}",
            token_account, reference_time
        );

        let query = CacheSql::GET_TOKEN_ACCOUNT_BALANCE;

        let connection = self.pg.get().await.context("Failed to get pg connection")?;
        let row = time::timeout(
            MAX_QUERY_SECONDS,
            connection.query_opt(query, &[&token_account.to_string(), &reference_time]),
        )
        .await
        .with_context(|| format!("Query timeout for token account: {}", token_account))??;

        if let Some(row) = row {
            let balance: Decimal = row.get(0);
            let balance = balance.to_u64().context("Balance exceeds u64 max value")?;
            debug!("Found balance {} for account: {}", balance, token_account);
            Ok(Some(balance))
        } else {
            debug!("No balance found for account: {}", token_account);
            Ok(None)
        }
    }

    /// Get supply of LP mint, but it might not be in this txn. If not, grab from cache.
    #[inline]
    async fn get_post_lp_mint_supply_with_cache(
        &self,
        decoded_transaction: &impl TransactionLike,
        mint: &str,
    ) -> Option<u64> {
        // First try to get supply from transaction accounts
        let supply_from_accts = decoded_transaction
            .get_account_data_after(mint)
            .ok()
            .flatten()
            .and_then(|bytes| {
                bytes
                    .get(36..44)
                    .map(|b| b.try_into())
                    .transpose()
                    .ok()
                    .flatten()
                    .map(u64::from_le_bytes)
            });

        match supply_from_accts {
            Some(supply) => {
                debug!("Found LP mint supply in transaction: {}", supply);
                Some(supply)
            }
            None => {
                debug!("LP mint not in transaction, checking cache/TSDB");
                // If not in transaction, try to get from timeseries DB
                let reference_time = decoded_transaction.get_block_time();

                match self.get_supply(mint, reference_time).await {
                    Ok(supply) => supply,
                    Err(_) => None,
                }
            }
        }
    }
}
