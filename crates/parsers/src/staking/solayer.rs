use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Context;
use async_trait::async_trait;
use solana_transaction_status::UiPartiallyDecodedInstruction;
use spl_token::solana_program::program_pack::Pack;
use spl_token::state::Mint;
use std::sync::Arc;
use step_ingestooor_idl_gens::solayer_staking_gen::InstructionUnion;
use step_ingestooor_sdk::dooot::{Dooot, MintUnderlyingDooot};
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::TransactionLike;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::get_partially_decoded_variant;
use tokio::sync::Mutex;

pub struct SolayerStaking;

const SOLAYER_PROGRAM_ID: &str = "endoLNCKTqDn8gSVnN2hDdpgACUPWHZTwoYnnMybpAT";

#[async_trait]
impl TransactionParserTrait for SolayerStaking {
    fn get_name(&self) -> &'static str {
        "SolayerStaking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            SOLAYER_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let ix_tree = txn.get_ix_tree()?;
        let root = ix_tree.root().context("No root in ix tree")?;
        let ix_iter = root.traverse_level_order().skip(1);

        let instructions: Vec<UiPartiallyDecodedInstruction> = ix_iter
            .filter_map(|node| {
                let instruction = node.data();
                let Some(instruction) = instruction.and_then(get_partially_decoded_variant) else {
                    return None;
                };

                if instruction.program_id != SOLAYER_PROGRAM_ID {
                    return None;
                }

                let bytes = match bs58::decode(&instruction.data).into_vec() {
                    Ok(bytes) => bytes,
                    Err(_) => return None, // Skip if decoding fails
                };

                if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
                    if matches!(
                        possible_ix,
                        InstructionUnion::Delegate(_) | InstructionUnion::Undelegate(_)
                    ) {
                        return Some(instruction.clone());
                    }
                }
                None
            })
            .collect();

        for instruction in instructions {
            let endo_avs = &instruction.accounts[1];
            let data_after = txn.get_account_data_after(endo_avs);

            println!("accounts: {:?}", instruction.accounts);
            println!("endo: {:?}", endo_avs);
            println!("data_after: {:?}", data_after);

            // get these from endo_avs account once Triton deploys the new version
            let underlying_mint = &instruction.accounts[2];
            let underlying_vault = &instruction.accounts[3];

            let pre_vault_balance = txn
                .get_pre_token_account_balance(underlying_vault)
                .ok()
                .flatten()
                .unwrap();

            let post_vault_balance = txn
                .get_post_token_account_balance(underlying_vault)
                .ok()
                .flatten()
                .unwrap();

            let post_underlying_supply = txn
                .get_account_data_after(underlying_mint)
                .ok()
                .flatten()
                .map(|bytes| Mint::unpack(&bytes))
                .transpose()?
                .map(|mint| mint.supply)
                .unwrap();

            let amt_per_parent = if post_underlying_supply == 0 {
                0.0
            } else {
                (post_vault_balance as f64) / (post_underlying_supply as f64)
            };

            let mint_underlying = Dooot::MintUnderlyings(MintUnderlyingDooot {
                mint_pubkey: underlying_mint.to_string(),
                mints: vec![underlying_vault.to_string()],
                mints_qty_per_one_parent: vec![amt_per_parent],
                platform_program_pubkey: SOLAYER_PROGRAM_ID.to_string(),
                time: txn.get_block_time(),
                total_underlying_amounts: vec![post_vault_balance.into()],
            });

            println!("underlying_mint: {:?}", underlying_mint);
            println!("underlying_vault: {:?}", underlying_vault);
            println!("pre_vault_balance: {:?}", pre_vault_balance);
            println!("post_vault_balance: {:?}", post_vault_balance);
            println!("post_underlying_supply: {:?}", post_underlying_supply);
            println!("amt_per_parent: {:?}", amt_per_parent);

            println!("mint_underlying: {:?}", mint_underlying);

            dooots.push(mint_underlying);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{SolayerStaking, TransactionParserTrait};
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    #[tokio::test]
    async fn test_solayer_staking() {
        let file = fs::read_to_string("./tests/solayer/solayer_delegate.json")
            .expect("Unable to read file");
        let txn: DecodedTransaction = serde_json::from_str(&file).expect("Unable to parse json");
        let solayer_staking = SolayerStaking;
        let mut dooots = vec![];
        let (cache, rpc, utils) = init_test_extras_bare().await;

        solayer_staking
            .invoke(&txn, &mut dooots, cache, rpc, &utils)
            .await
            .unwrap();

        assert_eq!(dooots.len(), 1);
    }
}
