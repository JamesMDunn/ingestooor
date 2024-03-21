use std::fmt;

use chrono::NaiveDateTime;
use postgres_types::ToSql;
use rust_decimal::Decimal;
use serde::{de::Visitor, Deserialize, Deserializer, Serialize};
use step_ingestooor_derive::Schema;

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_sol_transfer")]
#[schema(name = "SolTransfer", proc = "indexer.fn_insert_time_sol_transfer")]
pub struct SolTransferSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub source_pubkey: String,
    #[topic]
    pub destination_pubkey: String,
    pub amount: i64,
    pub parent_program: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_token_transfer")]
#[schema(name = "SplTransfer", proc = "indexer.fn_insert_time_token_transfer")]
pub struct SplTransferSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub source_pubkey: Option<String>,
    #[topic]
    pub destination_pubkey: Option<String>,
    #[topic]
    pub mint_pubkey: String,
    pub amount: Decimal,
    pub parent_program: Option<String>,
    #[serde(deserialize_with = "deserialize_spl_version")]
    pub spl_version: i16,
    pub tx_id: String,
}

//temporarily needed to account for the fact that spl_version is sometimes a string and sometimes a number
//during a conversion period
fn deserialize_spl_version<'de, D>(deserializer: D) -> Result<i16, D::Error>
where
    D: Deserializer<'de>,
{
    struct SplVersionVisitor;

    impl<'de> Visitor<'de> for SplVersionVisitor {
        type Value = i16;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a i16 string or number")
        }

        fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
            Ok(value as i16)
        }

        fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
            Ok(value as i16)
        }

        fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
            value.parse().map_err(serde::de::Error::custom)
        }
    }

    deserializer.deserialize_any(SplVersionVisitor)
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_time_token_balance")]
#[schema(
    name = "SplTokenBalance",
    proc = "indexer.fn_insert_time_token_balance"
)]
pub struct SplTokenBalanceSchema {
    pub time: NaiveDateTime,
    #[topic]
    pub owner_pubkey: String,
    #[topic]
    pub token_account_pubkey: String,
    #[topic]
    pub mint_pubkey: String,
    pub balance: Decimal,
}

#[derive(Serialize, Deserialize, Debug, Clone, ToSql, Default, Schema)]
#[postgres(name = "type_mint_supply_data")]
#[schema(name = "Supply", proc = "indexer.fn_insert_time_mint_supply")]
pub struct SupplySchema {
    pub block_time: NaiveDateTime,
    #[topic]
    pub mint: String,
    pub total_supply: Decimal,
    pub circulating_supply: Option<Decimal>,
    pub spl_version: i16,
}

#[cfg(test)]
mod tests {
    use crate::schema::SplTransferSchema;

    #[test]
    pub fn test_parse_spl_version_string_and_extra_fields() {
        let parse_test_string = "{\"time\": \"2024-03-20T17:55:29\",\r\n            \"source_pubkey\": \"5Q544fKrFoe6tsEbD7S8EmxGTJYAKtTVhAW5Q5pge4j1\",\r\n            \"destination_pubkey\": \"6LXutJvKUw8Q5ue2gCgKHQdAN4suWW8awzFVC6XCguFx\",\r\n            \"mint_pubkey\": \"D6y6PmrH47d2vTgXZjzADbp1bgQQF9Przk9UDRBJuM7R\",\r\n            \"amount\": 670039779311274,\r\n            \"source_balance\": \"79256243988641902\",\r\n            \"destination_balance\": \"0\",\r\n            \"parent_program\": \"JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4\",\r\n            \"spl_version\": \"12\",\r\n            \"tx_id\": \"Nbx6ajzZzA85MNQyA7emAQ6B5dcBVTqMaZQ41e4d32g5sievwrUawHYf2jGxDqfKnJU6xfxCGUskRmr76zJJmn9\"\r\n        }".as_bytes();
        let parsed = serde_json::from_slice::<SplTransferSchema>(&parse_test_string);
        eprintln!("{:?}", parsed);
        assert!(parsed.is_ok());
        let parsed = parsed.unwrap();
        assert_eq!(
            parsed.source_pubkey,
            Some("5Q544fKrFoe6tsEbD7S8EmxGTJYAKtTVhAW5Q5pge4j1".to_string())
        );
        assert_eq!(
            parsed.destination_pubkey,
            Some("6LXutJvKUw8Q5ue2gCgKHQdAN4suWW8awzFVC6XCguFx".to_string())
        );
        assert_eq!(
            parsed.mint_pubkey,
            "D6y6PmrH47d2vTgXZjzADbp1bgQQF9Przk9UDRBJuM7R"
        );
        assert_eq!(parsed.amount, "670039779311274".parse().unwrap());
        assert_eq!(
            parsed.parent_program,
            Some("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4".to_string())
        );

        //this is the specifically important assertion
        assert_eq!(parsed.spl_version, 12);

        assert_eq!(
            parsed.tx_id,
            "Nbx6ajzZzA85MNQyA7emAQ6B5dcBVTqMaZQ41e4d32g5sievwrUawHYf2jGxDqfKnJU6xfxCGUskRmr76zJJmn9"
        );
    }

    #[test]
    pub fn test_parse_spl_version_number_and_extra_fields() {
        let parse_test_string = "{\"time\": \"2024-03-20T17:55:29\",\r\n            \"source_pubkey\": \"5Q544fKrFoe6tsEbD7S8EmxGTJYAKtTVhAW5Q5pge4j1\",\r\n            \"destination_pubkey\": \"6LXutJvKUw8Q5ue2gCgKHQdAN4suWW8awzFVC6XCguFx\",\r\n            \"mint_pubkey\": \"D6y6PmrH47d2vTgXZjzADbp1bgQQF9Przk9UDRBJuM7R\",\r\n            \"amount\": 670039779311274,\r\n            \"source_balance\": \"79256243988641902\",\r\n            \"destination_balance\": \"0\",\r\n            \"parent_program\": \"JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4\",\r\n            \"spl_version\": 13,\r\n            \"tx_id\": \"Nbx6ajzZzA85MNQyA7emAQ6B5dcBVTqMaZQ41e4d32g5sievwrUawHYf2jGxDqfKnJU6xfxCGUskRmr76zJJmn9\"\r\n        }".as_bytes();
        let parsed = serde_json::from_slice::<SplTransferSchema>(&parse_test_string);
        eprintln!("{:?}", parsed);
        assert!(parsed.is_ok());
        let parsed = parsed.unwrap();
        assert_eq!(
            parsed.source_pubkey,
            Some("5Q544fKrFoe6tsEbD7S8EmxGTJYAKtTVhAW5Q5pge4j1".to_string())
        );
        assert_eq!(
            parsed.destination_pubkey,
            Some("6LXutJvKUw8Q5ue2gCgKHQdAN4suWW8awzFVC6XCguFx".to_string())
        );
        assert_eq!(
            parsed.mint_pubkey,
            "D6y6PmrH47d2vTgXZjzADbp1bgQQF9Przk9UDRBJuM7R"
        );
        assert_eq!(parsed.amount, "670039779311274".parse().unwrap());
        assert_eq!(
            parsed.parent_program,
            Some("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4".to_string())
        );

        //this is the specifically important assertion
        assert_eq!(parsed.spl_version, 13);

        assert_eq!(
            parsed.tx_id,
            "Nbx6ajzZzA85MNQyA7emAQ6B5dcBVTqMaZQ41e4d32g5sievwrUawHYf2jGxDqfKnJU6xfxCGUskRmr76zJJmn9"
        );
    }
}
