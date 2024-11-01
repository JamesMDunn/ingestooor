use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::Context;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use spl_token::solana_program::program_pack::Pack;
use std::collections::HashMap;
use std::sync::Arc;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use step_ingestooor_idl_gens::solayer_staking_gen::EndoAvs;
use step_ingestooor_sdk::dooot::Dooot;
use step_ingestooor_sdk::rpc::RpcInstance;
use step_ingestooor_sdk::trait_defs::cache::CacheLike;
use step_ingestooor_sdk::trait_defs::transaction::{TransactionLike, TransferDirection};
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
        let accts = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(SOLAYER_PROGRAM_ID));

        let mut avs_accounts = HashMap::new();

        // Extract AVS accounts
        for acct in accts {
            let post_acct_data = match acct.unpack_post_datum().ok().flatten() {
                Some(data) => data,
                None => continue, // Skip if unpacking fails (no datum)
            };
            let avs_account = match EndoAvs::deserialize(&mut &post_acct_data[8..]).ok() {
                Some(account) => account,
                None => continue, // Skip if deserialization fails (invalid EndoAvs data, should we DLQ here?)
            };

            let avs_token_mint = &avs_account.avs_token_mint;
            let delegated_token_mint = &avs_account.delegated_token_mint;
            let delegated_token_vault = &avs_account.delegated_token_vault;

            let avs_account = AvsDataInfo {
                avs_token_mint: avs_token_mint.to_string(), // AVS token mint (sonic, bitget, hashkey, bonk ...)
                delegated_token_mint: delegated_token_mint.to_string(), // sSOL mint
                delegated_token_vault: delegated_token_vault.to_string(), // sSOL vault
            };

            avs_accounts.insert(acct.pubkey.to_string(), avs_account);
        }
        println!("avs_accounts: {:?}", avs_accounts);

        let txn_signers = txn
            .get_account_keys()
            .iter()
            .filter(|a| a.signer)
            .collect::<Vec<_>>();

        let tree = txn.get_ix_tree()?;
        let root = tree.root().context("No root node found in ix tree")?;
        let ix_iter = root.traverse_level_order().skip(1);

        for node in ix_iter {
            let ix = node.data().context("No instruction found in node")?;
            let Some(ix) = get_partially_decoded_variant(ix) else {
                continue;
            };

            // Check if instruction is from Solayer program
            if ix.program_id != SOLAYER_PROGRAM_ID {
                continue;
            }

            // Check if instruction contains AVS account, otherwise skip coz its irrelevant
            let Some((avs_pubkey, avs_data)) = ix
                .accounts
                .iter()
                .find(|&a| avs_accounts.contains_key(a.as_str()))
                .and_then(|pubkey| Some((pubkey.clone(), avs_accounts.get(pubkey.as_str())?)))
            else {
                continue;
            };

            // Get the signer that is also in the ixs
            let Some(user) = ix
                .accounts
                .iter()
                .find(|&a| txn_signers.iter().any(|s| s.pubkey == *a))
            else {
                // No signer that is also in ixs here?
                continue;
            };

            println!("data: {:?} {:?}", avs_pubkey, avs_data);

            let ixs_scan = node
                .traverse_level_order()
                .skip(1)
                .filter_map(|kid| *kid.data());

            let txfer_amounts = txn.get_total_transfer_amounts_for_pubkey_ui_ixs(
                ixs_scan,
                &[user],
                &[&avs_data.delegated_token_mint, &avs_data.avs_token_mint],
                &[&avs_data.delegated_token_mint, &avs_data.avs_token_mint],
            )?;
            println!("txfer_amounts: {:?}", txfer_amounts);

            let avs_token_direction = txfer_amounts.get_direction(&avs_data.avs_token_mint, user);
            let delegated_token_direction = txfer_amounts.get_direction(&avs_data.delegated_token_mint, user);
            // println!("mint_direction: {:?}", avs_token_direction);

            // print true if delegated_token_direction is Send
            println!("delegated_token_direction: {:?}", match delegated_token_direction {
                TransferDirection::Send => true,
                _ => false,
            });

            match (avs_token_direction, delegated_token_direction) {
                (TransferDirection::Zero, TransferDirection::Zero) => {
                    // No transfer, neither delegate or undelegate
                    println!("No transfer");
                }
                (TransferDirection::Receive, TransferDirection::Send) => {
                    // Delegate
                    println!("Delegate??");
                }
                (TransferDirection::Send, TransferDirection::Receive) => {
                    // Undelegate
                    println!("Undelegate??");
                }
                _ => {
                    println!("Wat");
                }
            }

        }

        // let ix_tree = txn.get_ix_tree()?;
        // let root = ix_tree.root().context("No root in ix tree")?;
        // let ix_iter = root.traverse_level_order().skip(1);
        //
        // let instructions: Vec<UiPartiallyDecodedInstruction> = ix_iter
        //     .filter_map(|node| {
        //         let instruction = node.data();
        //         let instruction = instruction.and_then(get_partially_decoded_variant)?;
        //
        //         if instruction.program_id != SOLAYER_PROGRAM_ID {
        //             return None;
        //         }
        //
        //         let bytes = bs58::decode(&instruction.data).into_vec().ok()?;
        //
        //         if let Ok(possible_ix) = InstructionUnion::try_from_slice(&bytes) {
        //             if matches!(
        //                 possible_ix,
        //                 InstructionUnion::Delegate(_) | InstructionUnion::Undelegate(_)
        //             ) {
        //                 return Some(instruction.clone());
        //             }
        //         }
        //         None
        //     })
        //     .collect();
        //
        // for instruction in instructions {
        //     let endo_avs = &instruction.accounts[1];
        //     let data_after = txn.get_account_data_after(endo_avs)?.unwrap();
        //
        //     // let test = EndoAvs::deserialize(&mut &data_after[..]).unwrap();
        //     // println!("test: {:?}", test);
        //
        //     println!("accounts: {:?}", instruction.accounts);
        //     println!("endo: {:?}", endo_avs);
        //     println!("data_after: {:?}", data_after);
        //
        //     // get these from endo_avs account once Triton deploys the new version
        //
        //     let underlying_mint = &instruction.accounts[2]; // avs token mint (sonic, bitget, hashkey, bonk ...)
        //     let delegated_token_vault = &instruction.accounts[3]; // sSOL vault, each underying mint has own sSOL vault
        //     let delegated_token_mint = &instruction.accounts[4]; // sSOL mint (sSo14...ywEh)
        //     // let signer_delegated_token_account = &instruction.accounts[5]; // signer's sSOL account
        //     // let signer_underlying_token_account = &instruction.accounts[6]; // signer's underlying token account
        //
        //     let pre_vault_balance = txn
        //         .get_pre_token_account_balance(delegated_token_vault)
        //         .ok()
        //         .flatten()
        //         .context("Underlying vault not found")?;
        //
        //     let post_vault_balance = txn
        //         .get_post_token_account_balance(delegated_token_vault)
        //         .ok()
        //         .flatten()
        //         .context("Underlying vault not found")?;
        //
        //     let post_underlying_supply = txn
        //         .get_account_data_after(underlying_mint)
        //         .ok()
        //         .flatten()
        //         .map(|bytes| Mint::unpack(&bytes))
        //         .transpose()?
        //         .map(|mint| mint.supply)
        //         .context("Underlying mint not found")?;
        //
        //     let amt_per_parent = if post_underlying_supply == 0 {
        //         0.0
        //     } else {
        //         (post_vault_balance as f64) / (post_underlying_supply as f64)
        //     };
        //
        //     let mint_underlying = Dooot::MintUnderlyings(MintUnderlyingDooot {
        //         mint_pubkey: underlying_mint.to_string(),
        //         mints: vec![delegated_token_mint.to_string()],
        //         mints_qty_per_one_parent: vec![amt_per_parent],
        //         platform_program_pubkey: SOLAYER_PROGRAM_ID.to_string(),
        //         time: txn.get_block_time(),
        //         total_underlying_amounts: vec![post_vault_balance.into()],
        //     });
        //
        //     // let swap_dooot = Dooot::Swap(SwapDooot {
        //     //     in_amount,
        //     //     in_mint_pubkey: in_mint,
        //     //     out_amount,
        //     //     out_mint_pubkey: out_mint,
        //     //     parent_amm_program_pubkey: parent_amm_program,
        //     //     program_pubkey: JUP_V6_PROGRAM.to_string(),
        //     //     platform_referral_fee: referral_fee,
        //     //     referring_platform_account_pubkey: Some(referring_platform),
        //     //     swap_auth_pubkey: swapper,
        //     //     time: decoded_transaction.get_block_time(),
        //     //     market_pubkey: None,
        //     // });
        //
        //     println!("underlying_mint: {:?}", underlying_mint);
        //     println!("delegated_token_vault: {:?}", delegated_token_vault);
        //     println!("pre_vault_balance: {:?}", pre_vault_balance);
        //     println!("post_vault_balance: {:?}", post_vault_balance);
        //     println!("post_underlying_supply: {:?}", post_underlying_supply);
        //     println!("amt_per_parent: {:?}", amt_per_parent);
        //
        //     println!("mint_underlying: {:?}", mint_underlying);
        //
        //     dooots.push(mint_underlying);
        // }

        Ok(())
    }
}

#[derive(Debug)]
pub struct AvsDataInfo {
    pub avs_token_mint: String,
    pub delegated_token_mint: String,
    pub delegated_token_vault: String,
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

        assert_eq!(dooots.len(), 0);
    }
}
