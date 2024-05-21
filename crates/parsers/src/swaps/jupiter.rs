use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;

use rust_decimal::Decimal;
use step_ingestooor_idl_gens::jup_v6_gen::{EventUnion, FeeEvent, InstructionUnion};

use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{Schema, SwapSchema},
    trait_defs::{
        cache::CacheLike,
        transaction::{
            get_grouped_instructions, get_total_transfer_amounts_for_pubkey, FlattenedIxWithIndex,
            TransactionLike, TransferDirection,
        },
    },
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const JUP_V6_PROGRAM: &str = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4";

pub struct JupV6;

#[async_trait]
impl TransactionParserTrait for JupV6 {
    fn get_name(&self) -> &'static str {
        "Jupiter v6"
    }
    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            JUP_V6_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let grouped_instructions =
            get_grouped_instructions(decoded_transaction, |ix| match ix.instruction {
                UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ix)) => {
                    if ix.program_id != JUP_V6_PROGRAM {
                        return false;
                    }
                    let bytes = bs58::decode(&ix.data).into_vec();
                    if let Ok(bytes) = bytes {
                        if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
                            return matches!(
                                possible_ix,
                                InstructionUnion::Route(_)
                                    | InstructionUnion::RouteWithTokenLedger(_)
                                    | InstructionUnion::SharedAccountsRoute(_)
                                    | InstructionUnion::SharedAccountsRouteWithTokenLedger(_)
                                    | InstructionUnion::SharedAccountsExactOutRoute(_)
                                    | InstructionUnion::ExactOutRoute(_)
                            );
                        }
                    }
                    false
                }
                _ => false,
            })?;

        for grouped_ix in grouped_instructions {
            let inners = &grouped_ix.involved_instructions;
            let fee_events = Self::get_fee_events(inners)?;
            let swap_decoded_ix = get_partially_decoded_variant(
                grouped_ix.parent_instruction.instruction,
            )
            .ok_or(anyhow!(
                "Bad predicate for jup swaps. Did not get a PartiallyDecoded variant in tx {}",
                decoded_transaction.get_signature()
            ))?;
            let swap_instruction_data = &swap_decoded_ix.data;
            let swap_instruction_data = bs58::decode(swap_instruction_data).into_vec()?;
            let parsed_swap_ix = InstructionUnion::try_from_slice(&swap_instruction_data)?;

            let transfer_signer: &String;
            let swapper: String;

            let in_mint: String;
            let out_mint: String;

            let referring_platform: String;
            let referral_fee: Option<Decimal>;
            let parent_amm_program: Option<String> = None; // None for now

            match parsed_swap_ix {
                InstructionUnion::Route(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[1];
                    let destination_ata = &swap_decoded_ix.accounts[3];
                    let in_ata = &swap_decoded_ix.accounts[2];
                    let auth_ata_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    let in_ata_data = decoded_transaction.get_token_account_data_by_key(in_ata)?;
                    if auth_ata_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = auth_ata_data.owner.unwrap();
                    in_mint = in_ata_data.mint;
                    out_mint = swap_decoded_ix.accounts[5].clone();
                    referring_platform = swap_decoded_ix.accounts[6].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                InstructionUnion::RouteWithTokenLedger(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[1];
                    let destination_ata = &swap_decoded_ix.accounts[3];
                    let in_ata = &swap_decoded_ix.accounts[2];
                    let auth_ata_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    let in_ata_data = decoded_transaction.get_token_account_data_by_key(in_ata)?;
                    if auth_ata_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = auth_ata_data.owner.unwrap();
                    in_mint = in_ata_data.mint;
                    out_mint = swap_decoded_ix.accounts[5].clone();
                    referring_platform = swap_decoded_ix.accounts[6].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                InstructionUnion::SharedAccountsRoute(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[2];
                    let destination_ata = &swap_decoded_ix.accounts[6];
                    let destination_acct_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    if destination_acct_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = destination_acct_data.owner.unwrap();
                    in_mint = swap_decoded_ix.accounts[7].clone();
                    out_mint = swap_decoded_ix.accounts[8].clone();
                    referring_platform = swap_decoded_ix.accounts[9].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                InstructionUnion::SharedAccountsRouteWithTokenLedger(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[2];
                    let destination_ata = &swap_decoded_ix.accounts[6];
                    let destination_acct_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    if destination_acct_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = destination_acct_data.owner.unwrap();
                    in_mint = swap_decoded_ix.accounts[7].clone();
                    out_mint = swap_decoded_ix.accounts[8].clone();
                    referring_platform = swap_decoded_ix.accounts[9].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                InstructionUnion::ExactOutRoute(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[1];
                    let destination_ata = &swap_decoded_ix.accounts[3];
                    let destination_acct_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    if destination_acct_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = destination_acct_data.owner.unwrap();
                    in_mint = swap_decoded_ix.accounts[5].clone();
                    out_mint = swap_decoded_ix.accounts[6].clone();
                    referring_platform = swap_decoded_ix.accounts[7].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                InstructionUnion::SharedAccountsExactOutRoute(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[2];
                    let destination_ata = &swap_decoded_ix.accounts[6];
                    let destination_acct_data =
                        decoded_transaction.get_token_account_data_by_key(destination_ata)?;
                    if destination_acct_data.owner.is_none() {
                        // Missing owner
                        return Err(anyhow::anyhow!(
                            "Missing owner for {} in {}",
                            destination_ata,
                            decoded_transaction.get_signature()
                        ));
                    }
                    swapper = destination_acct_data.owner.unwrap();
                    in_mint = swap_decoded_ix.accounts[7].clone();
                    out_mint = swap_decoded_ix.accounts[8].clone();
                    referring_platform = swap_decoded_ix.accounts[9].clone();
                    let fee_event = fee_events
                        .iter()
                        .find(|e| e.account.to_string() == *referring_platform);
                    if let Some(fee_event) = fee_event {
                        referral_fee = Some(fee_event.amount.into());
                    } else {
                        referral_fee = None;
                    }
                }
                _ => {
                    // Unrelated jup ix
                    continue;
                }
            };

            let in_amount = get_total_transfer_amounts_for_pubkey(
                decoded_transaction,
                &grouped_ix.involved_instructions,
                transfer_signer,
                &in_mint,
                &TransferDirection::Send,
            )?
            .into();
            let out_amount = get_total_transfer_amounts_for_pubkey(
                decoded_transaction,
                &grouped_ix.involved_instructions,
                &swapper,
                &out_mint,
                &TransferDirection::Receive,
            )?
            .into();

            let swap_schema = Schema::Swap(SwapSchema {
                in_amount,
                in_mint_pubkey: in_mint,
                out_amount,
                out_mint_pubkey: out_mint,
                parent_amm_program_pubkey: parent_amm_program,
                program_pubkey: JUP_V6_PROGRAM.to_string(),
                platform_referral_fee: referral_fee,
                referring_platform_account_pubkey: Some(referring_platform),
                swap_auth_pubkey: swapper,
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                market_pubkey: None,
            });

            schema.push(swap_schema);
        }

        Ok(())
    }
}

impl JupV6 {
    pub fn get_fee_events(ixs: &[FlattenedIxWithIndex]) -> Result<Vec<FeeEvent>> {
        ixs.iter()
            .filter_map(|ix| {
                let Some(ix) = get_partially_decoded_variant(ix.instruction) else {
                    return None;
                };

                if ix.program_id != JUP_V6_PROGRAM {
                    return None;
                }

                let Ok(decoded) = bs58::decode(&ix.data).into_vec() else {
                    return Some(Err(anyhow::anyhow!(
                        "Invalid base58 in an instruction: {:?}",
                        ix
                    )));
                };

                let Ok(EventUnion::FeeEvent(event)) = EventUnion::try_from_slice(&decoded[8..])
                else {
                    return None;
                };

                Some(Ok(event))
            })
            .collect::<Result<Vec<FeeEvent>>>()
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
        trait_defs::cache::CacheLike,
    };

    use super::*;

    #[tokio::test]
    async fn parser_invoke() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        // Load test txn json
        let message_json = fs::read_to_string("./tests/jupiter/missing_ata.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = JupV6;
        parser
            .invoke(&decoded_txn, &mut schema, cache, rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 2);

        let expected_swapper = "CsWqRAhVyvQKbi8mPbkskLwBEgtsgZ4GUtmRd8B9DFEo";

        let Schema::Swap(route_ix) = &schema[0] else {
            panic!("Expected a swap schema");
        };
        // First ix was WSOL -> WIF
        let expected_in_amount = Decimal::from(1000000); // WSOL
        let expected_out_amount = Decimal::from(77399); // WIF
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm";

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;

        assert_eq!(expected_in_amount, actual_in_amount);
        assert_eq!(expected_out_amount, actual_out_amount);
        assert_eq!(expected_in_mint, actual_in_mint);
        assert_eq!(expected_out_mint, actual_out_mint);
        assert_eq!(expected_swapper, &route_ix.swap_auth_pubkey);

        let Schema::Swap(route_with_tl_ix) = &schema[1] else {
            panic!("Expected a swap schema");
        };
        // Second ix was WIF -> WSOL
        let expected_in_amount = Decimal::from(77399); // WIF
        let expected_out_amount = Decimal::from(1001314); // WSOL
        let expected_in_mint = "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm";
        let expected_out_mint = "So11111111111111111111111111111111111111112";

        let actual_in_amount = route_with_tl_ix.in_amount;
        let actual_out_amount = route_with_tl_ix.out_amount;
        let actual_in_mint = &route_with_tl_ix.in_mint_pubkey;
        let actual_out_mint = &route_with_tl_ix.out_mint_pubkey;

        assert_eq!(expected_in_amount, actual_in_amount);
        assert_eq!(expected_out_amount, actual_out_amount);
        assert_eq!(expected_in_mint, actual_in_mint);
        assert_eq!(expected_out_mint, actual_out_mint);
        assert_eq!(expected_swapper, &route_with_tl_ix.swap_auth_pubkey);
    }
}
