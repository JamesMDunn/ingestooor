use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::anyhow;
use anyhow::Context;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::drift_gen::InsuranceFundStake;
use step_ingestooor_idl_gens::drift_gen::SpotMarket;
use step_ingestooor_sdk::dooot::FarmInfoDooot;
use step_ingestooor_sdk::dooot::FarmInfoUnderlyingMintVault;
use step_ingestooor_sdk::dooot::GFarmStateDooot;
use step_ingestooor_sdk::dooot::UFarmStateDooot;
use step_ingestooor_sdk::dooot::{Dooot, MintUnderlyingDooot};
use step_ingestooor_sdk::trait_defs::cache::TimeSeriesCacheLike;
use step_ingestooor_sdk::trait_defs::transaction::AccountDatumIterItem;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;

pub struct Drift;

pub const DRIFT_PROGRAM_ID: &str = "dRiftyHA39MWEi3m9aunc5MzRF1JYuBsbn6VPcn33UH";

pub const SPOT_MARKET_DISCRIMINATOR: [u8; 8] = [0x64, 0xb1, 0x08, 0x6b, 0xa8, 0x41, 0x41, 0x27];
pub const INSURANCE_FUND_STAKE_DISCRIMINATOR: [u8; 8] =
    [0x6e, 0xca, 0x0e, 0x2a, 0x5f, 0x49, 0x5a, 0x5f];

#[async_trait]
impl TransactionParserTrait for Drift {
    fn get_name(&self) -> &'static str {
        "Drift"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::AccountId(
            DRIFT_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let time = decoded_transaction.get_block_time();
        let mut accounts = decoded_transaction
            .iter_accounts_filtered(|a| a.pubkey == DRIFT_PROGRAM_ID)
            .filter(|a| a.datum_changed);

        let mut global: Vec<Dooot> = vec![];
        let mut user: Vec<Dooot> = vec![];

        let mut spot_market_datum: Option<AccountDatumIterItem<'_>> = None;
        let mut insurance_fund_stake_datum: Option<AccountDatumIterItem<'_>> = None;

        for account in accounts {
            let Some(post) = account.unpack_post_datum()? else {
                log::warn!("Drift post datum empty");
                continue;
            };
            let discriminator = &post[0..8];

            if discriminator == SPOT_MARKET_DISCRIMINATOR {
                spot_market_datum = Some(account);
            } else if discriminator == INSURANCE_FUND_STAKE_DISCRIMINATOR {
                println!("found insurance fund stake");
                insurance_fund_stake_datum = Some(account);
            }

            if spot_market_datum.is_some() && insurance_fund_stake_datum.is_some() {
                println!("found both");
                break;
            }
        }

        if let Some(spot_market_datum) = spot_market_datum {
            let Some(post) = spot_market_datum.unpack_post_datum()? else {
                log::warn!("Drift post datum empty");
                return Ok(());
            };
            let spot_market = SpotMarket::deserialize(&mut &post[8..])?;
            if spot_market_datum.was_created {
                let farm_doot = FarmInfoDooot {
                    farm_pubkey: spot_market.pubkey.to_string(),
                    program_pubkey: DRIFT_PROGRAM_ID.to_string(),
                    deposit_token_vaults: vec![FarmInfoUnderlyingMintVault {
                        mint: spot_market.mint.to_string(),
                        vault: spot_market.insurance_fund.vault.to_string(),
                    }],
                    reward_token_vaults: vec![], // TODO figure this out
                };
                global.push(Dooot::FarmInfo(farm_doot));
            }

            if spot_market_datum.datum_changed {
                let farm_gstate_doot = GFarmStateDooot {
                    time,
                    farm_pubkey: spot_market.pubkey.to_string(),
                    last_updated_slot: Some(Decimal::from(
                        spot_market.insurance_fund.last_revenue_settle_ts, // todo: check if this is correct?
                    )),
                    reward_rates: vec![Decimal::from(
                        spot_market.insurance_fund.total_shares
                            / spot_market.insurance_fund.user_shares,
                    )],
                    reward_tokens_per_token_stored: vec![],
                };
                global.push(Dooot::GFarmState(farm_gstate_doot));
            }

            if let Some(insurance_fund_stake_datum) = insurance_fund_stake_datum {
                let Some(post) = insurance_fund_stake_datum.unpack_post_datum()? else {
                    log::warn!("Drift post datum empty");
                    return Ok(());
                };
                let insurance_fund_stake = InsuranceFundStake::deserialize(&mut &post[8..])?;
                let user_doot = UFarmStateDooot {
                    time,
                    user_pubkey: insurance_fund_stake_datum.pubkey.to_string(),
                    farm_pubkey: spot_market.pubkey.to_string(),
                    last_updated_slot: Some(Decimal::from(insurance_fund_stake.last_valid_ts)),
                    token_deposits: vec![Decimal::from(insurance_fund_stake.if_shares)],
                    reward_tokens_pending: vec![], // TODO figure this out
                    reward_tokens_complete: vec![],
                };
                user.push(Dooot::UFarmState(user_doot));
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::structs::simple_mem_cache::SimpleMemCache;

    use super::*;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use TransactionParserTrait;

    // #[tokio::test]
    // async fn invoke_test() {
    //     let cache = SimpleMemCache::new(None).await;
    //     let path = "./tests/marinade/txn_marinade_2LUunymVvw83ZvPtFjxnoyECaR8SEj8M6zoRus2mYVDNvSBSSRMHpBybYU5xVSd5AkNrnPBBGq7PhehZSSPNqH7Y.json";
    //     let message_json = fs::read_to_string(path).unwrap();
    //     let decoded_txn: DecodedTransaction = serde_json::from_str(&message_json).unwrap();
    //     let step_utils = Rc::new(StepUtils::new(None));
    //     let mut dooot = vec![];
    //     let parser: Drift = Drift;
    //     parser
    //         .invoke(&decoded_txn, &mut dooot, &cache, &step_utils)
    //         .await
    //         .unwrap();
    //     assert_eq!(dooot.len(), 1);

    //     let dooot = dooot.first().unwrap();
    // }
}
