use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use rust_decimal::Decimal;

use step_ingestooor_idl_gens::orca_whirlies_gen::InstructionUnion;

use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use crate::{TransactionParserFilter, TransactionParserTrait};
use tokio::sync::Mutex;

use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{Schema, SwapSchema},
    trait_defs::{
        cache::CacheLike,
        transaction::{
            get_grouped_instructions, get_total_transfer_amounts_for_pubkey, TransactionLike,
            TransferDirection,
        },
    },
    utils::{step_utils::StepUtils, util_fns::get_partially_decoded_variant},
};

pub const ORCA_WHIRLPOOL_PROGRAM: &str = "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc";

//depreciated on feb'23
// pub const ORCA_TOKEN_SWAP_V2: &str = "9W959DqEETiGZocYWCQPaJ6sBmUzgfxXfqGeTEdp3aQP";

pub struct OrcaWhirlpool;

#[async_trait]
impl TransactionParserTrait for OrcaWhirlpool {
    fn get_name(&self) -> &'static str {
        "Orca Whirlpool Program"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            ORCA_WHIRLPOOL_PROGRAM.to_string(),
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
                    if ix.program_id != ORCA_WHIRLPOOL_PROGRAM {
                        return false;
                    }
                    let bytes = bs58::decode(&ix.data).into_vec();
                    if let Ok(bytes) = bytes {
                        if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
                            return matches!(
                                possible_ix,
                                InstructionUnion::Swap(_) | InstructionUnion::TwoHopSwap(_)
                            );
                        }
                    }
                    false
                }
                _ => false,
            })?;
        let mut total_in_amount = Decimal::ZERO;
        let mut total_out_amount = Decimal::ZERO;
        let mut mint_map: HashMap<String, String> = HashMap::new();

        for grouped_ix in &grouped_instructions {
            let swap_decoded_ix = get_partially_decoded_variant(
                grouped_ix.parent_instruction.instruction,
            )
            .ok_or(anyhow!(
                "Bad predicate for orca swaps. Did not get a PartiallyDecoded variant in tx {}",
                decoded_transaction.get_signature()
            ))?;
            let swap_instruction_data = &swap_decoded_ix.data;
            let swap_instruction_data = bs58::decode(swap_instruction_data).into_vec()?;
            let parsed_swap_ix = InstructionUnion::try_from_slice(&swap_instruction_data)?;

            let transfer_signer: &String;
            let swapper: String;

            let in_mint: String;
            let out_mint: String;

            match parsed_swap_ix {
                InstructionUnion::Swap(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[1];
                    let token_a_owner_acc = &swap_decoded_ix.accounts[3]; //in_mint
                    let token_b_owner_acc = &swap_decoded_ix.accounts[5];
                    let auth = transfer_signer;
                    if auth.is_empty() {
                        return Err(anyhow!(
                            "Missing owner for {} in {}",
                            transfer_signer,
                            decoded_transaction.get_signature()
                        ));
                    };
                    swapper = auth.parse()?;
                    let in_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_a_owner_acc)?;
                    let out_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_b_owner_acc)?;
                    in_mint = in_ata_data.mint;
                    out_mint = out_ata_data.mint;
                    mint_map.insert(in_mint.clone(), out_mint.clone());
                }

                InstructionUnion::TwoHopSwap(_) => {
                    transfer_signer = &swap_decoded_ix.accounts[1];
                    let token_a_owner_acc = &swap_decoded_ix.accounts[4]; //in_mint
                    let token_b_owner_acc = &swap_decoded_ix.accounts[10];
                    let auth = transfer_signer;
                    if auth.is_empty() {
                        return Err(anyhow!(
                            "Missing owner for {} in {}",
                            transfer_signer,
                            decoded_transaction.get_signature()
                        ));
                    };
                    swapper = auth.parse()?;
                    let in_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_a_owner_acc)?;
                    let out_ata_data =
                        decoded_transaction.get_token_account_data_by_key(token_b_owner_acc)?;
                    in_mint = in_ata_data.mint;
                    out_mint = out_ata_data.mint;
                    mint_map.insert(in_mint.clone(), out_mint.clone());
                }

                _ => {
                    continue;
                }
            };

            let mut in_amount: Decimal;
            let mut out_amount: Decimal;

            if let Some((first_in_mint, first_out_mint)) = mint_map.iter().next() {
                if in_mint == *first_in_mint {
                    for ix in &grouped_instructions {
                        in_amount = get_total_transfer_amounts_for_pubkey(
                            decoded_transaction,
                            &ix.involved_instructions,
                            transfer_signer,
                            &in_mint,
                            &TransferDirection::Send,
                        )?
                        .into();
                        total_in_amount += in_amount;
                        out_amount = get_total_transfer_amounts_for_pubkey(
                            decoded_transaction,
                            &ix.involved_instructions,
                            &swapper,
                            first_out_mint,
                            &TransferDirection::Receive,
                        )?
                        .into();
                        total_out_amount += out_amount;
                    }
                }
            }

            let swap_schema = Schema::Swap(SwapSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                program_pubkey: ORCA_WHIRLPOOL_PROGRAM.to_string(),
                swap_auth_pubkey: swapper.clone(),
                in_mint_pubkey: in_mint.clone(),
                out_mint_pubkey: out_mint.clone(),
                in_amount: total_in_amount,
                out_amount: total_out_amount,
                referring_platform_account_pubkey: None,
                platform_referral_fee: None,
                parent_amm_program_pubkey: None,
                market_pubkey: Some(ORCA_WHIRLPOOL_PROGRAM.to_string()),
            });
            schema.push(swap_schema);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // sol -> orca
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
        let message_json = fs::read_to_string("./tests/orca/sol_orca_swap_tx.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));
        let mut schema = vec![];
        let parser = OrcaWhirlpool;
        parser
            .invoke(&decoded_txn, &mut schema, cache, rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(schema.len(), 3);

        let Schema::Swap(route_ix) = &schema[0] else {
            panic!("Expected a swap schema");
        };

        let expected_swapper = "HNarxovTeqhyjdVgn6jvDkkFRtbmGGPo5VoP4n9u31Ba";
        let expected_in_mint = "So11111111111111111111111111111111111111112";
        let expected_out_mint = "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE";
        let expected_in_amount = Decimal::from(5478545);
        let expected_out_amount = Decimal::from(500000);

        let actual_in_amount = route_ix.in_amount;
        let actual_out_amount = route_ix.out_amount;
        let actual_in_mint = &route_ix.in_mint_pubkey;
        let actual_out_mint = &route_ix.out_mint_pubkey;

        assert_eq!(route_ix.swap_auth_pubkey, expected_swapper);
        assert_eq!(actual_in_mint, expected_in_mint);
        assert_eq!(actual_out_mint, expected_out_mint);
        assert_eq!(actual_in_amount, expected_in_amount);
        assert_eq!(actual_out_amount, expected_out_amount);
    }
}
