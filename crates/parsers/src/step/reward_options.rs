use std::collections::HashMap;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;

use crate::{TransactionParserFilter, TransactionParserTrait};

use step_ingestooor_idl_gens::reward_options::{CallOptionDistributor, InstructionUnion};
use step_ingestooor_sdk::{
    dooot::{Dooot, RewardOptionUserDooot},
    trait_defs::{
        cache::TimeSeriesCacheLike,
        transaction::{TransactionLike, TxAccountInfoStage},
    },
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};

pub struct RewardOptions;

pub const REWARD_OPTIONS_PROGRAM_ID: &str = "RopsJ74nrtcsk9iND8CFFNjn5mxf1tFzF3RhMPJ3CdV";

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct Proof {
    #[serde(flatten)]
    inner: HashMap<String, UserProof>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct UserProof {
    amount: String,
}

#[async_trait]
impl TransactionParserTrait for RewardOptions {
    fn get_name(&self) -> &'static str {
        "RewardOptions"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            REWARD_OPTIONS_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let block_time = txn.get_block_time();
        for ix in txn.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
            let decoded = InstructionUnion::try_from_slice(&ix_bytes)?;

            // Process new distributor instruction
            match decoded {
                InstructionUnion::NewDistributor(_ix_params) => {
                    let distributor_pubkey = &part_dec.accounts[4];
                    let dist: CallOptionDistributor = txn.get_account_data_parsed_borsh(
                        distributor_pubkey,
                        "RO Distributor",
                        "NewDistributor",
                        TxAccountInfoStage::Post,
                        None,
                    )?;
                    let exp = chrono::DateTime::from_timestamp(dist.expiry as i64, 0)
                        .ok_or(anyhow!("Failed to convert expiry to datetime"))?
                        .naive_utc();

                    //this is a creation and we need to lookup the proof from data_location
                    //and create user doots for all users
                    let loc = dist.data_location.clone();
                    //make web request to the data location
                    let resp = reqwest::get(&loc)
                        .await
                        .context("fetching reward option proof")?;
                    let proof_map: Proof =
                        resp.json().await.context("parsing reward option proof")?;

                    //create user doots for all users
                    for (pubkey, proof) in proof_map.inner.into_iter() {
                        let user_dooot = RewardOptionUserDooot {
                            time: block_time,
                            distributor: distributor_pubkey.clone(),
                            user: pubkey.clone(),
                            index: dist.index,
                            writer: dist.writer.to_string(),
                            owner: dist.owner.to_string(),
                            strike_price: dist.strike_price,
                            expires_on: exp,
                            data_location: dist.data_location.clone(),
                            reward_mint: dist.reward_mint.to_string(),
                            price_mint: dist.price_mint.to_string(),
                            written_amount: proof
                                .amount
                                .parse()
                                .context("parsing written amount")?,
                            claimed_amount: 0,
                            paid_amount: 0,
                        };
                        dooots.push(Dooot::RewardOptionUser(user_dooot));
                    }
                }
                InstructionUnion::Exercise(ix_params) => {
                    // Distributor account should be at index 0
                    let distributor_pubkey = &part_dec.accounts[0];
                    let dist: CallOptionDistributor = txn.get_account_data_parsed_borsh(
                        distributor_pubkey,
                        "RO Distributor",
                        "NewDistributor",
                        TxAccountInfoStage::Post,
                        None,
                    )?;
                    let exp = chrono::DateTime::from_timestamp(dist.expiry as i64, 0)
                        .ok_or(anyhow!("Failed to convert expiry to datetime"))?
                        .naive_utc();
                    // Claimant account should be at index 1
                    let claimant_pubkey = &part_dec.accounts[1];

                    // Create user dooot to track remaining amount
                    let user_dooot = RewardOptionUserDooot {
                        time: block_time,
                        distributor: distributor_pubkey.clone(),
                        user: claimant_pubkey.clone(),
                        index: dist.index,
                        writer: dist.writer.to_string(),
                        owner: dist.owner.to_string(),
                        strike_price: dist.strike_price,
                        expires_on: exp,
                        data_location: dist.data_location,
                        reward_mint: dist.reward_mint.to_string(),
                        price_mint: dist.price_mint.to_string(),
                        written_amount: ix_params.authorized_amount - ix_params.exercise_amount,
                        claimed_amount: 0,
                        paid_amount: 0,
                    };

                    dooots.push(Dooot::RewardOptionUser(user_dooot));
                }
                _ => {}
            }
        }

        //temp return err to dlq everything
        Err(anyhow!("reward option testing"))
    }
}

#[cfg(test)]
mod tests {
    // Empty test as requested
    #[test]
    fn test_reward_options_parser() {
        // This is an empty test as per the requirements
    }
}
