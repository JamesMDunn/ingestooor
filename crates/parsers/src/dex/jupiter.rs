use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Ok, Result};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDateTime};
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;
use std::sync::mpsc::SyncSender;
use step_ingestooor_sdk::utils::step_account_reader::StepAccountReader;
use step_ingestooor_sdk::utils::util_fns::convert_blocktime_to_micros;
use step_ingestooor_sdk::{
    dooot::{ClobUserDooot, Dooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

pub struct JupiterLimitOrderV2;

const JUPITER_LO: &str = "jupoNjAxXgZ4rjzxzPMP4oxduvQsQtZzyknqvzYNrNu";
const JUPITER_LO_V2: &str = "j1o2qRpjcyUwEvwtcfhEQefh773ZgjxcVRry7LDqg5X";
const SELLING_SIGNER: &str = "j1oAbxxiDUWvoHxEDhWE7THLjEkDQW2cSHYn2vttxTF";
const ORDER_ACCOUNT_DISC: &[u8] = &[0x86, 0xad, 0xdf, 0xb9, 0x4d, 0x56, 0x1c, 0x33];
const DISC_LEN: usize = 8;

impl JupiterLimitOrderV2 {
    fn get_order_information(account: &[u8]) -> Result<OrderInfo> {
        let mut reader = StepAccountReader::new(account);
        let maker = reader.read_next_pubkey()?.to_string();
        let input_mint = reader.read_next_pubkey()?.to_string();
        let output_mint = reader.read_next_pubkey()?.to_string();
        reader.move_index_to(192);
        let unique_id = reader.read_next_le_u64()?.to_string();
        let ori_making_amount = reader.read_next_le_u64()?;
        let ori_taking_amount = reader.read_next_le_u64()?;
        let making_amount = reader.read_next_le_u64()?;
        let taking_amount = reader.read_next_le_u64()?;

        reader.move_index_to(240);
        let expired_tag = reader.read_next_le_u8()?;
        let expiry_ts = if expired_tag == 0 {
            None
        } else {
            let raw = reader.read_next_le_i64()?;
            Some(
                DateTime::from_timestamp(raw, 0)
                    .ok_or(anyhow!(
                        "Failed to convert expiry to datetime in JupiterLimitOrderV2"
                    ))?
                    .naive_utc(),
            )
        };
        Ok(OrderInfo {
            maker,
            input_mint,
            output_mint,
            unique_id,
            ori_making_amount,
            ori_taking_amount,
            making_amount,
            taking_amount,
            expiry_ts,
        })
    }
}
#[derive(Debug)]
struct OrderInfo {
    maker: String,
    input_mint: String,
    output_mint: String,
    unique_id: String,
    ori_making_amount: u64,
    ori_taking_amount: u64,
    making_amount: u64,
    taking_amount: u64,
    expiry_ts: Option<NaiveDateTime>,
}

#[async_trait]
impl TransactionParserTrait for JupiterLimitOrderV2 {
    fn get_name(&self) -> &'static str {
        "Jupiter Limit Order V2"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(JUPITER_LO.to_string()),
            TransactionParserFilter::ProgramId(JUPITER_LO_V2.to_string()),
        ]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();
        let accounts = txn.iter_accounts().filter(|a| {
            (a.owner_program == Some(JUPITER_LO)
                || a.owner_program == Some(JUPITER_LO_V2)
                || a.owner_program.is_none())
                && a.datum_changed
        });

        let signer = txn.get_first_signer().expect("failed to get signer");
        let is_buy = signer != SELLING_SIGNER;

        for acct in accounts {
            let buf = if acct.owner_program.is_some() {
                acct.unpack_post_datum()?
                    .ok_or_else(|| anyhow!("Missing post datum for {}", acct.pubkey))?
            } else {
                acct.unpack_pre_datum()?
                    .ok_or_else(|| anyhow!("Missing pre datum for {}", acct.pubkey))?
            };

            let (disc, data) = buf.split_at(DISC_LEN);
            if disc != ORDER_ACCOUNT_DISC {
                continue;
            }

            let info = Self::get_order_information(data)?;

            let price = if is_buy {
                Decimal::from(info.making_amount as i128)
                    .checked_div(Decimal::from(info.taking_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "Failed to calc price (buy): taking_amount ({}) was zero",
                            info.taking_amount
                        )
                    })?
            } else {
                Decimal::from(info.taking_amount as i128)
                    .checked_div(Decimal::from(info.making_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "Failed to calc price (sell): making_amount ({}) was zero",
                            info.making_amount
                        )
                    })?
            };

            let unfilled_qty = if is_buy {
                Decimal::from(info.ori_taking_amount as i128)
                    .checked_sub(Decimal::from(info.taking_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "Failed to calc unfilled_qty (buy): taking ({}) > ori_taking ({})",
                            info.taking_amount,
                            info.ori_taking_amount
                        )
                    })?
            } else {
                Decimal::from(info.ori_making_amount as i128)
                    .checked_sub(Decimal::from(info.making_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "Failed to calc unfilled_qty (sell): making ({}) > ori_making ({})",
                            info.making_amount,
                            info.ori_making_amount
                        )
                    })?
            };

            let prog = acct
                .owner_program
                .map(|p| p.to_string())
                .unwrap_or_else(|| JUPITER_LO_V2.to_string());

            let clob_user_dooot = ClobUserDooot {
                time,
                program: prog.clone(),
                market: prog,
                account: acct.pubkey.to_string(),
                owner: info.maker,
                order_id: info.unique_id,
                is_buy,
                price,
                unfilled_qty,
                base_mint: info.input_mint,
                quote_mint: info.output_mint,
                expiry_ts: info.expiry_ts,
            };
            dooot.push(Dooot::ClobUser(clob_user_dooot));
        }
        Ok(())
    }
}

impl StateSource for JupiterLimitOrderV2 {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let timestamp = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let accts = acct_provider.program_accounts(
            Pubkey::from_str(JUPITER_LO).expect("failed to parse program_id to pubkey"),
            Some(ORDER_ACCOUNT_DISC),
        );
        for acct in accts {
            let data = acct.account.data();
            if data.starts_with(ORDER_ACCOUNT_DISC) {
                let info = Self::get_order_information(data)?;
                let owner_program = acct.account.owner().to_string();

                let price = Decimal::from(info.making_amount as i128)
                    .checked_div(Decimal::from(info.taking_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "get_state price failed: taking_amount ({}) was zero",
                            info.taking_amount
                        )
                    })?;

                // unfilled_qty = ori_taking_amount − taking_amount
                let unfilled_qty = Decimal::from(info.ori_taking_amount as i128)
                    .checked_sub(Decimal::from(info.taking_amount as i128))
                    .ok_or_else(|| {
                        anyhow!(
                            "get_state unfilled_qty failed: taking ({}) > ori_taking ({})",
                            info.taking_amount,
                            info.ori_taking_amount
                        )
                    })?;
                let clob_user_dooot = ClobUserDooot {
                    time: timestamp,
                    program: owner_program.clone(),
                    market: owner_program,
                    account: acct.pubkey.to_string(),
                    owner: info.maker,
                    order_id: info.unique_id,
                    is_buy: true, //cannot detect whether this is buy or sell in the state init
                    price,
                    unfilled_qty,
                    base_mint: info.input_mint,
                    quote_mint: info.output_mint,
                    expiry_ts: info.expiry_ts,
                };
                tx.send(Dooot::ClobUser(clob_user_dooot))?;
            }
        }
        Ok(())
    }
    fn get_name(&self) -> &'static str {
        "Jupiter Limit Order V2"
    }
}
#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    use super::*;
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use TransactionParserTrait;

    #[tokio::test]
    async fn initialize_order() {
        let f_str = fs::read_to_string("./tests/jupiter/jup-lo-real.json").unwrap();
        let f_json: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(serde_json::from_str(&f_str).unwrap())
                .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JupiterLimitOrderV2 = JupiterLimitOrderV2;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        if let Dooot::ClobUser(clob) = &dooot[0] {
            assert_eq!(clob.is_buy, true);
            assert_eq!(clob.order_id, "9665897764384212524");
            assert_eq!(
                clob.price,
                Decimal::from_str("1.091703917058585710924776669").unwrap()
            );
            assert_eq!(clob.unfilled_qty, Decimal::from_str("0").unwrap());
            assert_eq!(
                clob.base_mint,
                "So11111111111111111111111111111111111111112"
            );
            assert_eq!(
                clob.quote_mint,
                "vSoLxydx6akxyMD9XEcPvGYNGq6Nn66oqVb3UkGkei7"
            );
        } else {
            panic!("Expected a ClobUser variant in initialize_order");
        }
    }
    #[tokio::test]
    async fn fill_order() {
        let f_str = fs::read_to_string("./tests/jupiter/jup-lo-fill-order.json").unwrap();
        let f_json: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(serde_json::from_str(&f_str).unwrap())
                .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JupiterLimitOrderV2 = JupiterLimitOrderV2;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        if let Dooot::ClobUser(clob) = &dooot[0] {
            assert_eq!(clob.is_buy, false);
            assert_eq!(clob.order_id, "17145284959675887166");
            assert_eq!(
                clob.price,
                Decimal::from_str("6.8254811269109967368323403465").unwrap()
            );
            assert_eq!(clob.unfilled_qty, Decimal::from_str("4255878932").unwrap());
            assert_eq!(
                clob.base_mint,
                "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"
            );
            assert_eq!(
                clob.quote_mint,
                "So11111111111111111111111111111111111111112"
            );
        } else {
            panic!("Expected a ClobUser variant in fill_order");
        }
    }
    #[tokio::test]
    async fn cancel_order() {
        let f_str = fs::read_to_string("./tests/jupiter/jup-lo-cancel-order.json").unwrap();
        let f_json: DecodedTransaction =
            DecodedTransaction::from_rabbit_message_json(serde_json::from_str(&f_str).unwrap())
                .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JupiterLimitOrderV2 = JupiterLimitOrderV2;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 1);

        if let Dooot::ClobUser(clob) = &dooot[0] {
            assert_eq!(clob.is_buy, true);
            assert_eq!(clob.order_id, "16616626560520775950");
            assert_eq!(
                clob.price,
                Decimal::from_str("24.57636538381420678574464221").unwrap()
            );
            assert_eq!(clob.unfilled_qty, Decimal::from_str("0").unwrap());
            assert_eq!(
                clob.base_mint,
                "71Jvq4Epe2FCJ7JFSF7jLXdNk1Wy4Bhqd9iL6bEFELvg"
            );
            assert_eq!(
                clob.quote_mint,
                "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
            );
        } else {
            panic!("Expected a ClobUser variant in cancel_order");
        }
    }
}
