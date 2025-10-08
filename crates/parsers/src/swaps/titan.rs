use anyhow::Result;
use async_trait::async_trait;
use step_ingestooor_sdk::{
    dooot::Dooot,
    trait_defs::transaction::TransactionLike,
    utils::{
        step_account_reader::StepAccountReader, step_utils::StepUtils,
        util_fns::get_partially_decoded_variant,
    },
};

use crate::TransactionParserTrait;

pub const TITAN_SWAPS_PROGRAM_ID: &str = "T1TANpTeScyeqVzzgNViGDNrkQ6qHz9KrSBS4aNXvGT";
pub const TITAN_SWAP_DISC: &[u8] = &[86, 183, 163, 144, 0, 50, 173, 28];
pub struct TitanSwaps;

#[async_trait]
impl TransactionParserTrait for TitanSwaps {
    fn get_name(&self) -> &'static str {
        "TitanSwaps"
    }

    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            TITAN_SWAPS_PROGRAM_ID.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let grouped_ixs = txn.get_grouped_instructions(|ix| {
            let pid = ix.get_ix_program_id(txn);
            if pid != TITAN_SWAPS_PROGRAM_ID {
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

            return matches!(disc, TITAN_SWAP_DISC);
        })?;

        for g_ix in grouped_ixs {
            let Some(parent_ix) =
                get_partially_decoded_variant(g_ix.parent_instruction.instruction)
            else {
                continue;
            };

            let auth = &parent_ix.accounts[0];
            let in_mint = &parent_ix.accounts[2];
            let out_mint = &parent_ix.accounts[4];

            let transfer_amounts = txn.get_total_transfer_amounts_for_pubkey_flattened_ixs(
                g_ix.involved_instructions.iter(),
                &[auth],
                &[in_mint],
                &[out_mint],
            )?;

            let in_amount = transfer_amounts.get_in_amount_u64(in_mint, auth);
            let out_amount = transfer_amounts.get_out_amount_u64(out_mint, auth);

            let decoded_ix_data = bs58::decode(&parent_ix.data).into_vec()?;

            let fee_info = Self::extract_fee_info(&decoded_ix_data)?;

            log::info!("{} {} {} {:?}", txn.get_signature(), in_amount, out_amount, fee_info);
        }

        Ok(())
    }
}

#[derive(Debug)]
pub struct TitanFeeInfo {
    pub provider_fee_bps: u16,
    pub service_fee_bps: u16,
}

impl TitanSwaps {
    pub fn extract_fee_info(ix_data: &[u8]) -> Result<TitanFeeInfo> {
        let mut reader = StepAccountReader::new(ix_data);
        reader.advance_unclamped(8 + 8 + 8 + 1);
        let provider_fee_bps = reader.read_next_le_u16()?;
        let service_fee_bps = reader.read_next_le_u16()?;
        Ok(TitanFeeInfo {
            provider_fee_bps,
            service_fee_bps,
        })
    }
}
