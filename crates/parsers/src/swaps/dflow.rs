use anyhow::{Context, Result};
use async_trait::async_trait;
use rust_decimal::Decimal;
use step_ingestooor_idl_gens::dflow_gen::dflow::{
    events::{FeeEvent, SwapEvent},
    utils::Event,
};
use step_ingestooor_sdk::{
    dooot::{Dooot, SwapEventDooot},
    trait_defs::transaction::{FlattenedIxWithIndex, TransactionLike},
    utils::{
        step_account_reader::StepAccountReader, step_utils::StepUtils,
        util_fns::get_partially_decoded_variant,
    },
};

use crate::{TransactionParserFilter, TransactionParserTrait};

pub const DFLOW_PROGRAM_ID: &str = "DF1ow4tspfHX9JwWJsAb9epbkA8hmpSEAtxXy1V27QBH";
//swap
pub const DFLOW_SWAP_DISC: &[u8] = &[248, 198, 158, 145, 225, 117, 135, 200];
//swap2
pub const DFLOW_SWAP2_DISC: &[u8] = &[65, 75, 63, 76, 235, 91, 91, 136];
//swap2_with_destination
pub const DFLOW_SWAP2_WITH_DEST_DISC: &[u8] = &[95, 123, 213, 246, 122, 1, 86, 231];
//swap2_with_destination_native
pub const DFLOW_SWAP2_WITH_DEST_NATIVE_DISC: &[u8] = &[222, 100, 184, 146, 186, 196, 105, 165];
//swap_with_destination
pub const DFLOW_SWAP_WITH_DEST_DISC: &[u8] = &[168, 172, 24, 77, 197, 156, 135, 101];
//swap_with_destination_native
pub const DFLOW_SWAP_WITH_DEST_NATIVE_DISC: &[u8] = &[205, 77, 127, 108, 241, 32, 196, 195];
pub const DFLOW_EVENT_IX_DISC: &[u8] = &[0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];

pub struct DFlowSwaps;

#[async_trait]
impl TransactionParserTrait for DFlowSwaps {
    fn get_name(&self) -> &'static str {
        "DFlowSwaps"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            DFLOW_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let grouped_ixs = txn.get_grouped_instructions(|ix| {
            let pid = ix.get_ix_program_id(txn);
            if pid != DFLOW_PROGRAM_ID {
                return false;
            }

            let Some(ix) = get_partially_decoded_variant(ix.instruction) else {
                return false;
            };

            let Ok(dec) = bs58::decode(&ix.data).into_vec() else {
                return false;
            };

            let Some(disc) = dec.get(0..8) else {
                return false;
            };

            matches!(
                disc,
                DFLOW_SWAP_DISC
                    | DFLOW_SWAP2_DISC
                    | DFLOW_SWAP2_WITH_DEST_DISC
                    | DFLOW_SWAP2_WITH_DEST_NATIVE_DISC
                    | DFLOW_SWAP_WITH_DEST_DISC
                    | DFLOW_SWAP_WITH_DEST_NATIVE_DISC
            )
        })?;

        for g_ix in grouped_ixs {
            let Some(parent_ix) =
                get_partially_decoded_variant(g_ix.parent_instruction.instruction)
            else {
                continue;
            };

            let dec = bs58::decode(&parent_ix.data).into_vec()?;
            let disc = dec.get(0..8).context("Invalid instruction data")?;

            let auth;

            match disc {
                DFLOW_SWAP_DISC
                | DFLOW_SWAP2_DISC
                | DFLOW_SWAP2_WITH_DEST_DISC
                | DFLOW_SWAP2_WITH_DEST_NATIVE_DISC
                | DFLOW_SWAP_WITH_DEST_DISC
                | DFLOW_SWAP_WITH_DEST_NATIVE_DISC => {
                    // Index is the same for all ixs so far, but leaving like this for easy maintainability
                    auth = &parent_ix.accounts[3];
                }
                _ => {
                    continue;
                }
            }

            let event_info = Self::find_swap_event(&g_ix.involved_instructions)?;

            let swap_event = event_info.swap_event.context("Swap event not found")?;
            let in_mint = swap_event.input_mint.to_string();
            let out_mint = swap_event.output_mint.to_string();
            let in_amount = swap_event.input_amount;
            let out_amount = swap_event.output_amount;

            let (referring_platform_account_pubkey, platform_referral_fee, fee_mint_is_in_mint) =
                match event_info.fee_event {
                    Some(fee_event) => {
                        let fee_mint = fee_event.mint.to_string();
                        let fee_amount = fee_event.amount;
                        let fee_ta = fee_event.account.to_string();
                        let fee_owner = {
                            let data = txn
                                .get_account_data_after(&fee_ta)?
                                .context("Fee token account should still exist after swap")?;
                            let mut reader = StepAccountReader::new(&data);
                            reader.read_next_pubkey()?.to_string()
                        };
                        let fee_mint_is_in_mint = fee_mint == in_mint;

                        (
                            Some(fee_owner),
                            Some(Decimal::from(fee_amount)),
                            Some(fee_mint_is_in_mint),
                        )
                    }
                    None => (None, None, None),
                };

            let swap_dooot = Dooot::SwapEvent(SwapEventDooot {
                time: txn.get_block_time(),
                program_pubkey: DFLOW_PROGRAM_ID.to_string(),
                swap_auth_pubkey: auth.to_string(),
                in_mint_pubkey: in_mint,
                out_mint_pubkey: out_mint,
                in_amount: Decimal::from(in_amount),
                out_amount: Decimal::from(out_amount),
                fee_mint_is_in_mint,
                referring_platform_account_pubkey,
                platform_referral_fee,
                parent_amm_program_pubkey: None,
                market_pubkey: None,
                fees: vec![],
                slippage_bps: None,
                tx_sig: txn.get_signature().to_string(),
            });

            dooot.push(swap_dooot);
        }

        Ok(())
    }
}

pub struct DFlowEventInfo {
    pub swap_event: Option<SwapEvent>,
    pub fee_event: Option<FeeEvent>,
}

impl DFlowSwaps {
    pub fn find_swap_event(ixs: &[FlattenedIxWithIndex]) -> Result<DFlowEventInfo> {
        let mut swap_event: Option<SwapEvent> = None;
        let mut fee_event: Option<FeeEvent> = None;

        for ix in ixs {
            let Some(ix) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            let Ok(dec) = bs58::decode(&ix.data).into_vec() else {
                continue;
            };

            let Some(disc) = dec.get(0..8) else {
                continue;
            };

            if matches!(disc, DFLOW_EVENT_IX_DISC) {
                let data_slice = dec.get(8..).context("Invalid slice")?;
                let event = Event::try_from_slice(data_slice)?;
                match event {
                    Event::SwapEvent(event) => {
                        if swap_event.is_none() {
                            swap_event.replace(event);
                        } else {
                            return Err(anyhow::anyhow!(
                                "Multiple swap events found for same set of ixs"
                            ));
                        }
                    }
                    Event::FeeEvent(event) => {
                        if fee_event.is_none() {
                            fee_event.replace(event);
                        } else {
                            return Err(anyhow::anyhow!(
                                "Multiple fee events found for same set of ixs"
                            ));
                        }
                    }
                }
            }
        }

        Ok(DFlowEventInfo {
            swap_event,
            fee_event,
        })
    }
}
