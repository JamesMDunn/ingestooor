use chrono::NaiveDateTime;

pub struct ChCacheSql;

impl ChCacheSql {
    pub fn get_with_max_age_and_ref_time(
        cache_key: &str,
        reference_time: NaiveDateTime,
        max_age: u64,
    ) -> String {
        format!(
            "SELECT * from vw_cache_get_max_age_and_ref_time(cache_key = '{}', reference_time = '{}', max_age = {})",
            cache_key, reference_time, max_age
        )
    }

    pub fn get_with_ref_time(cache_key: &str, reference_time: NaiveDateTime) -> String {
        format!(
            "SELECT * from vw_cache_get_ref_time(cache_key = '{}', reference_time = '{}')",
            cache_key, reference_time
        )
    }

    pub fn get_latest(cache_key: &str) -> String {
        format!(
            "SELECT * from vw_cache_get_latest(cache_key = '{}')",
            cache_key
        )
    }

    pub fn get_mint_decimals(mint: &str) -> String {
        format!("SELECT * from vw_get_mint_decimals(mint = {})", mint)
    }

    pub fn get_supply(mint_pubkey: &str, reference_time: NaiveDateTime) -> String {
        format!(
            "SELECT * from vw_global_time_mint_supply(mint_pubkey = '{}', time = '{}')",
            mint_pubkey, reference_time
        )
    }

    pub fn get_token_account_balance(
        token_account_pubkey: &str,
        reference_time: NaiveDateTime,
    ) -> String {
        format!(
            "SELECT * from vw_user_time_token_balance(token_account_pubkey = '{}', time = '{}')",
            token_account_pubkey, reference_time
        )
    }

    pub const BASIC_SET: &'static str =
        "INSERT INTO timeseries_cache (cache_key, cache_value, as_of)
         VALUES (?, ?, ?)";

    pub const SET_WITH_AS_OF: &'static str =
        "INSERT INTO timeseries_cache (cache_key, cache_value, as_of)
         VALUES (?, ?, ?);";

    pub const DEL: &'static str = "DELETE FROM timeseries_cache WHERE cache_key = ?;";
}
