use std::{collections::HashMap, sync::mpsc::SyncSender};

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use log::{debug, error, info};
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use tokio::runtime::Runtime;

use crate::{
    state_source::{AccountProvider, StateSource},
    TransactionParserFilter, TransactionParserTrait,
};

use step_ingestooor_idl_gens::reward_options::{CallOptionDistributor, InstructionUnion};
use step_ingestooor_sdk::{
    dooot::{
        Dooot, RewardOptionExerciseEventDooot, RewardOptionGlobalDooot, RewardOptionUserDooot,
    },
    trait_defs::{cache::TimeSeriesCacheLike, transaction::TransactionLike},
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};

pub struct RewardOptionsParser;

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
impl TransactionParserTrait for RewardOptionsParser {
    fn get_name(&self) -> &'static str {
        "RewardOptionsParser"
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
        for ix in txn.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            let ix_bytes = bs58::decode(&part_dec.data).into_vec()?;
            let decoded = InstructionUnion::try_from_slice(&ix_bytes)?;

            // Track distributor accounts
            let distributor_accounts = txn.get_accounts_typed_borsh::<CallOptionDistributor>()?;

            // Process new distributors
            for acct in distributor_accounts.into_iter() {
                if !acct.is_changed {
                    continue;
                }
                if let Some(post_data) = acct.get_post()? {
                    let post_data = &post_data.0;
                    // Create a global dooot for the distributor
                    let exp = chrono::DateTime::from_timestamp(post_data.expiry as i64, 0)
                        .ok_or(anyhow!("Failed to convert expiry to datetime"))?
                        .naive_utc();
                    let global_dooot = RewardOptionGlobalDooot {
                        updated_time: txn.get_block_time(),
                        distributor_pubkey: acct.pubkey.to_string(),
                        writer: post_data.writer.to_string(),
                        owner: post_data.owner.to_string(),
                        index: post_data.index,
                        strike_price: post_data.strike_price,
                        expires_on: exp,
                        data_location: post_data.data_location.clone(),
                        reward_mint: post_data.reward_mint.to_string(),
                        price_mint: post_data.price_mint.to_string(),
                        written_amount: post_data.max_total_amount_claim,
                        claimed_amount: post_data.total_amount_claimed,
                        written_users: post_data.max_num_nodes as u64,
                        claimed_users: post_data.num_nodes_claimed,
                    };

                    dooots.push(Dooot::RewardOptionGlobal(global_dooot));

                    //if pre_datum is not present, this is a creation and we need to lookup the proof from data_location
                    //and create user doots for all users
                    if !acct.pre_bytes_exist() {
                        //lookup proof from data_location
                        let loc = post_data.data_location.clone();
                        //make web request to the data location
                        let resp = reqwest::get(&loc)
                            .await
                            .context("fetching reward option proof")?;
                        let proof_map: Proof =
                            resp.json().await.context("parsing reward option proof")?;

                        //create user doots for all users
                        for (pubkey, proof) in proof_map.inner.into_iter() {
                            let user_dooot = RewardOptionUserDooot {
                                time: txn.get_block_time(),
                                distributor: acct.pubkey.to_string(),
                                user: pubkey.clone(),
                                amount_remaining: proof.amount.parse().context("parsing amount")?,
                            };
                            dooots.push(Dooot::RewardOptionUser(user_dooot));
                        }
                    }
                }
            }

            // Process exercise instructions
            if let InstructionUnion::Exercise(ix_params) = decoded {
                // Get the current datetime for the dooot timestamp
                let now = chrono::Utc::now().naive_utc();

                // Distributor account should be at index 0
                let distributor_pubkey = &part_dec.accounts[0];
                // Claimant account should be at index 1
                let claimant_pubkey = &part_dec.accounts[1];

                // Create exercise event dooot
                let exercise_dooot = RewardOptionExerciseEventDooot {
                    time: now,
                    distributor: distributor_pubkey.clone(),
                    user: claimant_pubkey.clone(),
                    amount_total: ix_params.authorized_amount,
                    amount_claimed: ix_params.exercise_amount,
                };

                // Create user dooot to track remaining amount
                let user_dooot = RewardOptionUserDooot {
                    time: now,
                    distributor: distributor_pubkey.clone(),
                    user: claimant_pubkey.clone(),
                    amount_remaining: ix_params.authorized_amount - ix_params.exercise_amount,
                };

                dooots.push(Dooot::RewardOptionExerciseEvent(exercise_dooot));
                dooots.push(Dooot::RewardOptionUser(user_dooot));
            }
        }

        //temp return err to dlq everything
        Err(anyhow!("reward option testing"))
        //Ok(())
    }
}

impl StateSource for RewardOptionsParser {
    fn get_name(&self) -> &'static str {
        "RewardOptionsParser"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        info!("begin get state for reward options");

        // Fetch all distributors
        let program_id = REWARD_OPTIONS_PROGRAM_ID.parse::<Pubkey>()?;
        let distributor_disc =
            &solana_sdk::hash::hash("account:CallOptionDistributor".as_bytes()).to_bytes()[0..8];

        let rt = Runtime::new().context("creating runtime")?;

        debug!("loading call option distributors");

        // Get all program accounts and filter for distributors
        for acct in acct_provider.program_accounts(program_id, None) {
            let data = acct.account.data();
            if data.len() < 8 {
                continue;
            }

            let (disc, rest) = data.split_at(8);
            if disc != distributor_disc {
                continue;
            }

            // Deserialize the distributor
            match CallOptionDistributor::deserialize(&mut &rest[..]) {
                Ok(distributor) => {
                    let now = chrono::Utc::now().naive_utc();
                    let exp = chrono::DateTime::from_timestamp(distributor.expiry as i64, 0)
                        .ok_or(anyhow!("Failed to convert expiry to datetime"))?
                        .naive_utc();

                    // Create global dooot
                    let global_dooot = RewardOptionGlobalDooot {
                        updated_time: now,
                        distributor_pubkey: acct.pubkey.to_string(),
                        writer: distributor.writer.to_string(),
                        owner: distributor.owner.to_string(),
                        index: distributor.index,
                        strike_price: distributor.strike_price,
                        expires_on: exp,
                        data_location: distributor.data_location.clone(),
                        reward_mint: distributor.reward_mint.to_string(),
                        price_mint: distributor.price_mint.to_string(),
                        written_amount: distributor.max_total_amount_claim,
                        claimed_amount: distributor.total_amount_claimed,
                        written_users: distributor.max_num_nodes as u64,
                        claimed_users: distributor.num_nodes_claimed,
                    };

                    tx.send(Dooot::RewardOptionGlobal(global_dooot))?;

                    //we need to lookup the proof from data_location
                    //and create user doots for all users
                    let loc = distributor.data_location;
                    //make web request to the data location
                    let resp = rt
                        .block_on(reqwest::get(&loc))
                        .context("fetching reward option proof")?;
                    let proof_map: Proof = rt
                        .block_on(resp.json())
                        .context("parsing reward option proof")?;

                    //create user doots for all users
                    for (pubkey, proof) in proof_map.inner.into_iter() {
                        let user_dooot = RewardOptionUserDooot {
                            time: now,
                            distributor: acct.pubkey.to_string(),
                            user: pubkey.clone(),
                            amount_remaining: proof.amount.parse().context("parsing amount")?,
                        };
                        tx.send(Dooot::RewardOptionUser(user_dooot))?;
                    }
                }
                Err(e) => {
                    error!("Error deserializing distributor: {}", e);
                    return Err(anyhow!("Failed to deserialize distributor"));
                }
            }
        }

        Ok(())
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
