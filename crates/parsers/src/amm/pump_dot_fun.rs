use anyhow::{anyhow, Result};
use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::{CurveType, Dooot, LPInfoDooot, LPInfoUnderlyingMintVault, MintUnderlyingsGlobalDooot},
    trait_defs::{cache::TimeSeriesCacheLike, transaction::TransactionLike},
    utils::{step_account_reader::StepAccountReader, step_utils::StepUtils},
};

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const PUMP_FUN_AMM_PROGRAM: &str = "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA";

pub struct PumpFunAMM;

pub const PUMP_FUN_POOL_DISCRIMINANT: &[u8] = &[0xf1, 0x9a, 0x6d, 0x04, 0x11, 0xb1, 0x6d, 0xbc];

#[derive(Debug)]
pub struct PumpFunPoolInfo {
    pub base_mint: String,
    pub quote_mint: String,
    pub lp_mint: String,
    pub base_mint_ata: String,
    pub quote_mint_ata: String,
    pub lp_supply: u64,
}

#[async_trait]
impl TransactionParserTrait for PumpFunAMM {
    fn get_name(&self) -> &'static str {
        "PumpFunAMM"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            PUMP_FUN_AMM_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();
        let acct_iter = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(PUMP_FUN_AMM_PROGRAM));

        for acct in acct_iter {
            let Some(post) = acct.unpack_post_datum()? else {
                continue;
            };

            let disc = post
                .get(..8)
                .ok_or_else(|| anyhow!("No disc for Pump Pool"))?;

            match disc {
                PUMP_FUN_POOL_DISCRIMINANT => {
                    let pool_info = Self::extract_pool_info(&post)?;

                    println!("pool_info: {:?}", pool_info);
                    let base_ata = &pool_info.base_mint_ata;
                    let quote_ata = &pool_info.quote_mint_ata;

                    let Ok((pre_base, post_base)) = txn.get_pre_and_post_token_balance(base_ata)
                    else {
                        continue;
                    };
                    let Ok((pre_quote, post_quote)) = txn.get_pre_and_post_token_balance(quote_ata)
                    else {
                        continue;
                    };

                    let base_changed = post_base.is_some() && pre_base != post_base;
                    let quote_changed = post_quote.is_some() && pre_quote != post_quote;

                    if acct.was_created {
                        let lp_info_dooot = Dooot::LPInfo(LPInfoDooot {
                            time,
                            curve_type: CurveType::ConstantProduct,
                            lp_mint: Some(pool_info.lp_mint.clone()),
                            pool: acct.pubkey.to_string(),
                            underlyings: vec![
                                LPInfoUnderlyingMintVault {
                                    mint: pool_info.base_mint.clone(),
                                    vault: base_ata.clone(),
                                },
                                LPInfoUnderlyingMintVault {
                                    mint: pool_info.quote_mint.clone(),
                                    vault: quote_ata.clone(),
                                },
                            ],
                            program: PUMP_FUN_AMM_PROGRAM.to_string(),
                        });

                        dooot.push(lp_info_dooot);
                    }

                    if !base_changed && !quote_changed && !acct.datum_changed {
                        continue;
                    }

                    let post_base_balance = post_base
                        .map(|b| b.ui_token_amount.amount.parse::<u64>())
                        .transpose()?;
                    let post_quote_balance = post_quote
                        .map(|b| b.ui_token_amount.amount.parse::<u64>())
                        .transpose()?;

                    let (Some(post_base_balance), Some(post_quote_balance)) =
                        (post_base_balance, post_quote_balance)
                    else {
                        continue;
                    };

                    let mints_qty_per_one_parent = if pool_info.lp_supply == 0 {
                        vec![0.0, 0.0]
                    } else {
                        vec![
                            (post_base_balance as f64) / (pool_info.lp_supply as f64),
                            (post_quote_balance as f64) / (pool_info.lp_supply as f64),
                        ]
                    };

                    let mu_dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                        discriminant_id: acct.pubkey.to_string(),
                        mint_pubkey: pool_info.lp_mint,
                        mints: vec![pool_info.base_mint, pool_info.quote_mint],
                        mints_qty_per_one_parent,
                        platform_program_pubkey: PUMP_FUN_AMM_PROGRAM.to_string(),
                        time,
                        total_underlying_amounts: vec![
                            post_base_balance.into(),
                            post_quote_balance.into(),
                        ],
                    });

                    dooot.push(mu_dooot);
                }
                _ => {
                    continue;
                }
            }
        }

        Ok(())
    }
}

impl PumpFunAMM {
    pub fn extract_pool_info(data: &[u8]) -> Result<PumpFunPoolInfo> {
        let mut reader = StepAccountReader::new(data);
        reader.move_index_to(43);

        let base_mint = reader.read_next_pubkey()?.to_string();
        let quote_mint = reader.read_next_pubkey()?.to_string();
        let lp_mint = reader.read_next_pubkey()?.to_string();

        let base_mint_ata = reader.read_next_pubkey()?.to_string();
        let quote_mint_ata = reader.read_next_pubkey()?.to_string();
        let lp_supply = reader.read_next_le_u64()?;

        Ok(PumpFunPoolInfo {
            base_mint,
            quote_mint,
            lp_mint,
            base_mint_ata,
            quote_mint_ata,
            lp_supply,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::test_utils::init_test_extras_bare,
    };

    use super::*;

    #[tokio::test]
    async fn test_extract_pool_info() {
        let file = fs::read_to_string("./tests/pump_fun/lp_1.json").unwrap();
        let json = serde_json::from_str(&file).unwrap();
        let txn = DecodedTransaction::from_rabbit_message_json(json).unwrap();
        let parser = PumpFunAMM {};
        let (step_utils, cache) = init_test_extras_bare().await;

        let mut dooots = vec![];
        parser
            .invoke(&txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        println!("{:?}", dooots);
    }
}
