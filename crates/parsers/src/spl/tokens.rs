use anyhow::{anyhow, Context, Result};
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::option_serializer::OptionSerializer;
use step_ingestooor_sdk::utils::token_metadata::{
    get_metadata_extension_data_from_tlv, MetadataExtensionData,
};

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::SyncSender;

use async_trait::async_trait;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use step_ingestooor_sdk::dooot::{DoootTrait, MintInfoDooot};
use step_ingestooor_sdk::utils::spl_ixs::HasAuthority;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{
    check_token_account_type, convert_blocktime_to_micros, TokenAccountType,
};
use step_ingestooor_sdk::{
    dooot::{
        Dooot, MintSupplyGlobalDooot, TokenBalanceUserDooot, TokenMissingOwnerGlobalDooot,
        TokenTransferEventDooot,
    },
    trait_defs::transaction::TransactionLike,
    utils::{
        constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
        spl_ixs::TokenParsedInstruction,
        util_fns::{get_program_id_of_ix, get_spl_version_from_program_id},
    },
};

pub struct TokenTransfer;

#[async_trait]
impl TransactionParserTrait for TokenTransfer {
    fn get_name(&self) -> &'static str {
        "Token transfer"
    }
    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![
            TransactionParserFilter::ProgramId(TOKEN_PROGRAM_ID.to_string()),
            TransactionParserFilter::ProgramId(TOKEN_2022_PROGRAM_ID.to_string()),
        ]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let time = txn.get_block_time();
        let account_keys = txn.get_account_keys();
        //put account keys in a map to check for missing owners
        let all_accts_in_tx: HashSet<String> =
            account_keys.iter().map(|a| a.pubkey.clone()).collect();

        let mut local_dooot = Vec::new();

        // Iterate through all token accounts and get changed balances

        let placeholder_vec = Vec::new();
        let pre_balances = match txn.get_pre_token_balances() {
            OptionSerializer::Some(v) => v,
            _ => &placeholder_vec,
        };
        let post_balances = match txn.get_post_token_balances() {
            OptionSerializer::Some(v) => v,
            _ => &placeholder_vec,
        };
        // Create lookup maps for faster access
        let pre_balance_map: HashMap<_, _> =
            pre_balances.iter().map(|b| (b.account_index, b)).collect();
        let post_balance_map: HashMap<_, _> =
            post_balances.iter().map(|b| (b.account_index, b)).collect();

        let account_indicies: HashSet<_> = pre_balance_map
            .keys()
            .chain(post_balance_map.keys())
            .collect();

        for acct_idx in account_indicies {
            let acct = account_keys
                .get(*acct_idx as usize)
                .context("UNREACHABLE - Account should have a valid index in this case")?;
            let pk = &acct.pubkey;
            let pre_balance = pre_balance_map.get(acct_idx);
            let post_balance = post_balance_map.get(acct_idx);

            // if post balance = None, Balance = 0, using pre info
            match (pre_balance, post_balance) {
                (pre_balance_info, Some(post_balance)) => {
                    let balance_changed = match pre_balance_info {
                        Some(info) => {
                            // Pre balance exists, check if balance changed
                            let pre_balance = &info.ui_token_amount.amount;
                            let post_balance = &post_balance.ui_token_amount.amount;
                            pre_balance != post_balance
                        }
                        None => {
                            // Pre balance doesn't exist, balance "changed" in this case,
                            // From nothing to something
                            true
                        }
                    };

                    if !balance_changed {
                        continue;
                    }

                    let balance_u64 = post_balance.ui_token_amount.amount.parse::<u64>()?;
                    let mint = &post_balance.mint;
                    let OptionSerializer::Some(ref pid) = post_balance.program_id else {
                        continue;
                    };
                    let OptionSerializer::Some(ref owner) = post_balance.owner else {
                        continue;
                    };

                    let balance_dooot = Dooot::TokenBalanceUser(TokenBalanceUserDooot {
                        balance: balance_u64.into(),
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner.clone(),
                        token_account_pubkey: pk.to_string(),
                        time,
                        spl_version: get_spl_version_from_program_id(pid),
                    });

                    local_dooot.push(balance_dooot);
                }
                (Some(pre_balance), None) => {
                    // Account was closed, balance = 0
                    let mint = &pre_balance.mint;
                    let OptionSerializer::Some(ref pid) = pre_balance.program_id else {
                        continue;
                    };
                    let OptionSerializer::Some(ref owner) = pre_balance.owner else {
                        continue;
                    };

                    let balance_dooot = Dooot::TokenBalanceUser(TokenBalanceUserDooot {
                        balance: Decimal::ZERO,
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner.clone(),
                        token_account_pubkey: pk.to_string(),
                        time,
                        spl_version: get_spl_version_from_program_id(pid),
                    });

                    local_dooot.push(balance_dooot);
                }
                (None, None) => {
                    // Created then deleted in same tx
                    // Not needed
                    continue;
                }
            }
        }

        // Then, get all mints with changed supplies
        let acct_iter = txn.iter_accounts().filter(|a| {
            let Some(owner) = a.post_owner_program else {
                return false;
            };

            owner == TOKEN_PROGRAM_ID || owner == TOKEN_2022_PROGRAM_ID
        });
        for acct in acct_iter {
            let Some(owner_program) = acct.post_owner_program else {
                // Already guaranteed to be Some above
                continue;
            };

            if let Some(data) = acct.post_datum {
                if data.is_empty() {
                    continue;
                }
            }

            let post_info = acct.unpack_post_datum()?.and_then(|bytes| {
                let acct_type = check_token_account_type(owner_program, &bytes)?;
                Some((acct_type, bytes))
            });
            let pre_info = acct.unpack_pre_datum()?.and_then(|bytes| {
                let acct_type = check_token_account_type(owner_program, &bytes)?;
                Some((acct_type, bytes))
            });

            // If post mint = None, Supply = 0, using pre info
            match (pre_info, post_info) {
                (pre, Some((acct_type, post_bytes))) => {
                    // Post data exists, write if supply changed
                    match acct_type {
                        TokenAccountType::TokenKegMint
                        | TokenAccountType::TokenT22MintWithExtensions
                        | TokenAccountType::TokenT22Mint => {
                            let mint = acct.pubkey;
                            let extracted_metadata = post_bytes.get(166..).and_then(|tlv_data| {
                                get_metadata_extension_data_from_tlv(tlv_data)?.metadata
                            });

                            if let Some(metadata) = extracted_metadata {
                                // Emit a metadata dooot if data present
                                let mi_dooot = Dooot::MintInfo(MintInfoDooot {
                                    time,
                                    name: Some(metadata.name),
                                    symbol: Some(metadata.symbol),
                                    metadata_uri: Some(metadata.uri),
                                    mint: mint.to_string(),
                                    ..Default::default()
                                });

                                dooot.push(mi_dooot);
                            }

                            let supply_changed = match pre {
                                Some((_, pre_bytes)) => {
                                    let pre_supply_bytes = &pre_bytes[36..44];
                                    let post_supply_bytes = &post_bytes[36..44];

                                    pre_supply_bytes != post_supply_bytes
                                }
                                None => true,
                            };

                            if !supply_changed {
                                continue;
                            }

                            let supply_u64 = u64::from_le_bytes(post_bytes[36..44].try_into()?);
                            let spl_version = get_spl_version_from_program_id(owner_program);
                            let supply_dooot = Dooot::MintSupplyGlobal(MintSupplyGlobalDooot {
                                block_time: time,
                                mint: mint.to_string(),
                                total_supply: supply_u64.into(),
                                spl_version,
                            });

                            local_dooot.push(supply_dooot);
                        }
                        _ => {
                            // Ignore non-mint accounts
                            continue;
                        }
                    }
                }
                (Some((acct_type, _)), None) => match acct_type {
                    // Pre data exists but not post,
                    // Acct was closed, emut supply = 0 dooot
                    TokenAccountType::TokenKegMint
                    | TokenAccountType::TokenT22MintWithExtensions
                    | TokenAccountType::TokenT22Mint => {
                        let mint = acct.pubkey;
                        let spl_version = get_spl_version_from_program_id(owner_program);
                        let supply_dooot = Dooot::MintSupplyGlobal(MintSupplyGlobalDooot {
                            block_time: time,
                            mint: mint.to_string(),
                            total_supply: Decimal::ZERO,
                            spl_version,
                        });

                        local_dooot.push(supply_dooot);
                    }
                    _ => {
                        // Ignore non-mint accounts
                        continue;
                    }
                },
                (None, None) => {
                    // Created then deleted in same tx
                    // Not needed
                    continue;
                }
            }
        }

        for ix in txn.get_flattened_ixs() {
            if let UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) = ix.instruction {
                if parsed.program_id != TOKEN_PROGRAM_ID
                    && parsed.program_id != TOKEN_2022_PROGRAM_ID
                {
                    continue;
                }

                let des_ix =
                    serde_json::from_value::<TokenParsedInstruction>(parsed.parsed.clone())?;

                // Transfer values
                let amount: Decimal;
                let source: Option<String>;
                let destination: Option<String>;
                let mint: String;
                let parent_program: Option<String>;

                // One off check for new mints, to upsert decimals in db
                if let TokenParsedInstruction::InitializeMint(init_ix) = &des_ix {
                    let new_mint = init_ix.mint.clone();
                    let decimals: i16 = init_ix.decimals.into();
                    let mint_authority = init_ix.mint_authority.clone();
                    let spl_version = get_spl_version_from_program_id(&parsed.program_id);

                    let metadata_row = Dooot::MintInfo(MintInfoDooot {
                        time,
                        mint: new_mint.clone(),
                        symbol: None,
                        name: None,
                        description: None,
                        logouri: None,
                        token_standard: None,
                        decimals: Some(decimals),
                        spl_version: Some(spl_version),
                        mint_authority: Some(mint_authority),
                        metadata_uri: None,
                        metadata_fetch_success: None,
                        nft_collection_key: None,
                    });

                    //push these to the real dooot vec so they are always first
                    dooot.push(metadata_row);
                }
                if let TokenParsedInstruction::TokenInitializeTokenMetadata(init_ix) = &des_ix {
                    let new_mint = init_ix.mint.clone();
                    let symbol = init_ix.symbol.clone();
                    let name = init_ix.name.clone();
                    let uri = init_ix.uri.clone();
                    let mint_authority = init_ix.mint_authority.clone();
                    let spl_version = get_spl_version_from_program_id(&parsed.program_id);
                    let metadata_row = Dooot::MintInfo(MintInfoDooot {
                        time,
                        mint: new_mint.clone(),
                        symbol: Some(symbol.replace('\0', "")),
                        name: Some(name.replace('\0', "")),
                        description: None,
                        logouri: None,
                        token_standard: None,
                        decimals: None,
                        spl_version: Some(spl_version),
                        mint_authority,
                        metadata_uri: Some(uri.replace('\0', "")),
                        metadata_fetch_success: None,
                        nft_collection_key: None,
                    });
                    dooot.push(metadata_row);
                }
                if let TokenParsedInstruction::TokenUpdateField(update_ix) = &des_ix {
                    let field = update_ix.field.clone();
                    let mut description = None;
                    let mut name = None;
                    let mut symbol = None;
                    let mut uri = None;
                    // confirm mint is the same as the one in the metadata https://github.com/solana-labs/solana-program-library/blob/master/token/program-2022/src/extension/token_metadata/processor.rs#L61
                    let mint = update_ix.metadata.clone();
                    // can be more keys but for now we only care about these
                    match field.as_str() {
                        "description" => {
                            description = Some(update_ix.value.clone().replace('\0', ""));
                        }
                        "name" => {
                            name = Some(update_ix.value.clone().replace('\0', ""));
                        }
                        "uri" => {
                            uri = Some(update_ix.value.clone().replace('\0', ""));
                        }
                        "symbol" => {
                            symbol = Some(update_ix.value.clone().replace('\0', ""));
                        }
                        _ => {}
                    };

                    let metadata_row = Dooot::MintInfo(MintInfoDooot {
                        time,
                        mint,
                        symbol,
                        name,
                        description,
                        logouri: None,
                        token_standard: None,
                        decimals: None,
                        spl_version: None,
                        mint_authority: None,
                        metadata_uri: uri,
                        metadata_fetch_success: None,
                        nft_collection_key: None,
                    });
                    dooot.push(metadata_row);
                }

                match &des_ix {
                    TokenParsedInstruction::TokenTransfer(transfer_ix) => {
                        let destination_acct = &transfer_ix.destination;
                        let token_account_data =
                            txn.get_token_account_data_by_key(destination_acct)?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.amount.into();
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenTransferChecked(transfer_ix) => {
                        let destination_acct = &transfer_ix.destination;
                        let token_account_data =
                            txn.get_token_account_data_by_key(destination_acct)?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.token_amount.amount.parse()?;
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenTransferCheckedWithFee(transfer_ix) => {
                        let destination_acct = &transfer_ix.destination;
                        let token_account_data =
                            txn.get_token_account_data_by_key(destination_acct)?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.token_amount.amount.parse()?;
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenMintTo(mint_ix) => {
                        let destination_acct = &mint_ix.account;
                        let token_account_data =
                            txn.get_token_account_data_by_key(destination_acct)?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_ix.amount.into();
                        source = None;
                        mint = mint_ix.mint.clone();
                    }
                    TokenParsedInstruction::TokenMintToChecked(mint_checked) => {
                        let destination_acct = &mint_checked.account;
                        let token_account_data =
                            txn.get_token_account_data_by_key(destination_acct)?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_checked.token_amount.amount.parse()?;
                        source = None;
                        mint = mint_checked.mint.clone();
                    }
                    TokenParsedInstruction::TokenBurn(burn_ix) => {
                        let source_acct = &burn_ix.account;
                        let token_account_data = txn.get_token_account_data_by_key(source_acct)?;
                        let source_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        source = Some(source_auth);
                        destination = None;
                        amount = burn_ix.amount.into();
                        mint = burn_ix.mint.clone();
                    }
                    TokenParsedInstruction::TokenBurnChecked(burn_ix) => {
                        let source_acct = &burn_ix.account;
                        let token_account_data = txn.get_token_account_data_by_key(source_acct)?;
                        let source_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        source = Some(source_auth);
                        destination = None;
                        amount = burn_ix.token_amount.amount.parse()?;
                        mint = burn_ix.mint.clone();
                    }
                    _ => {
                        continue;
                    }
                }

                // Assign `parent_program` if inner
                if ix.is_inner {
                    let parent_ix = txn.get_outer_instructions().get(ix.index as usize);
                    if let Some(p_ix) = parent_ix {
                        parent_program = get_program_id_of_ix(p_ix);
                    } else {
                        parent_program = None;
                    }
                } else {
                    parent_program = None;
                }

                //if token is sent to a wallet but that wallet is not in the accounts for
                //this transaction, add a dooot row for it in a place that tx history looks
                if let Some(dest_auth) = destination.clone() {
                    if !all_accts_in_tx.contains(&dest_auth) {
                        local_dooot.push(Dooot::TokenMissingOwner(TokenMissingOwnerGlobalDooot {
                            time,
                            owner_pubkey: dest_auth,
                            signature: txn.get_signature().to_owned(),
                        }))
                    }
                }

                let spl_version = get_spl_version_from_program_id(&parsed.program_id);
                let transfer_dooot_rows = Dooot::TokenTransferEvent(TokenTransferEventDooot {
                    amount,
                    source_pubkey: source.clone(),
                    destination_pubkey: destination.clone(),
                    mint_pubkey: mint.clone(),
                    parent_program,
                    spl_version,
                    tx_id: txn.get_signature().to_owned(),
                    time,
                });

                local_dooot.push(transfer_dooot_rows);
            }
        }

        //order the dooots by type to optimize the message count
        local_dooot.sort_unstable_by_key(|a| a.get_dooot_name());
        dooot.append(&mut local_dooot);

        Ok(())
    }
}

impl StateSource for TokenTransfer {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
    ) -> Result<()> {
        let time = acct_provider.get_block_time();
        let time_stamp = convert_blocktime_to_micros(time, Some(0), None)?;

        // let mut ptr_accounts = HashMap::new();

        let accs_iter = acct_provider.all_accounts().filter_map(|acc| {
            let acc_data = acc.account.data();
            let owner_id = acc.account.owner().to_string();
            if let Some(token_account_type) = check_token_account_type(&owner_id, acc_data) {
                if matches!(
                    token_account_type,
                    TokenAccountType::TokenKegTokenAccount
                        | TokenAccountType::TokenT22TokenAccount
                        | TokenAccountType::TokenT22TokenAccountWithExtensions
                        | TokenAccountType::TokenKegMint
                        | TokenAccountType::TokenT22Mint
                        | TokenAccountType::TokenT22MintWithExtensions
                ) {
                    return Some((acc, token_account_type));
                }
            }
            None
        });

        // process accounts in parallel
        for (a, acct_type) in accs_iter {
            let account_pubkey = a.pubkey.to_string();
            let acc_data = a.account.data();
            let spl_version = get_spl_version_from_program_id(&a.account.owner().to_string());

            match acct_type {
                TokenAccountType::TokenKegTokenAccount
                | TokenAccountType::TokenT22TokenAccount
                | TokenAccountType::TokenT22TokenAccountWithExtensions => {
                    let balance: u64 = u64::from_le_bytes(acc_data[64..72].try_into()?);
                    if balance == 0 {
                        continue;
                    }

                    let balance_dooot_rows = Dooot::TokenBalanceUser(TokenBalanceUserDooot {
                        balance: Decimal::from(balance),
                        time: time_stamp,
                        mint_pubkey: Pubkey::try_from(&acc_data[0..32])?.to_string(),
                        owner_pubkey: Pubkey::try_from(&acc_data[32..64])?.to_string(),
                        token_account_pubkey: account_pubkey.clone(),
                        spl_version,
                    });
                    tx.send(balance_dooot_rows)?;
                }
                TokenAccountType::TokenKegMint
                | TokenAccountType::TokenT22Mint
                | TokenAccountType::TokenT22MintWithExtensions => {
                    if matches!(acct_type, TokenAccountType::TokenT22MintWithExtensions) {
                        // Get extensions data from tlv data
                        if let Some(tlv_data) = acc_data.get(166..) {
                            if let Some(MetadataExtensionData {
                                pointer_address,
                                metadata,
                            }) = get_metadata_extension_data_from_tlv(tlv_data)
                            {
                                match (metadata, pointer_address) {
                                    (Some(metadata), _) => {
                                        // Just use metadata
                                        let mi_dooot = Dooot::MintInfo(MintInfoDooot {
                                            time: time_stamp,
                                            mint: account_pubkey.clone(),
                                            metadata_uri: Some(metadata.uri),
                                            name: Some(metadata.name),
                                            symbol: Some(metadata.symbol),
                                            ..Default::default()
                                        });

                                        tx.send(mi_dooot)?;
                                    }
                                    (None, Some(_ptr_addr)) => {
                                        // For now do nothing
                                        // if ptr_addr == a.pubkey {
                                        //     // We should already handle mints that point to themselves above.
                                        //     continue;
                                        // }

                                        // ptr_accounts.insert(ptr_addr, a.pubkey);
                                    }
                                    (None, None) => {
                                        // Do nothing
                                    }
                                }
                            }
                        }
                    }
                    // Emit a dooot for decimals
                    let decimals = acc_data[0x2c];

                    let mi_dooot = Dooot::MintInfo(MintInfoDooot {
                        time: time_stamp,
                        mint: account_pubkey.clone(),
                        decimals: Some(decimals as i16),
                        ..Default::default()
                    });

                    tx.send(mi_dooot)?;

                    // Emit a dooot for supply
                    let supply = u64::from_le_bytes(acc_data[36..44].try_into()?);

                    let supply_row = Dooot::MintSupplyGlobal(MintSupplyGlobalDooot {
                        block_time: time_stamp,
                        mint: account_pubkey.clone(),
                        spl_version,
                        total_supply: supply.into(),
                    });

                    tx.send(supply_row)?;
                }
                _ => continue,
            }
        }

        // TODO: Do iteration over ptr accounts,
        // But we may not need for now
        // for acct in acct_provider.all_accounts() {
        //     let pk = acct.pubkey;
        //     if !ptr_accounts.contains_key(&pk) {
        //         continue;
        //     }
        //     let data = acct.account.data();
        // }

        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "TokenTransfer"
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::step_utils::StepUtils,
    };

    use super::*;
    use crate::TokenTransfer;
    #[tokio::test]
    async fn update_field() {
        let message_json = fs::read_to_string("./tests/spl/update-field.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = TokenTransfer;

        parser
            .invoke(&decoded_txn, &mut dooot, &step_utils)
            .await
            .unwrap();

        // 4 total dooots
        // 3 mint metadata rows, 1 initalize mint for dec, 1 for metadata, 1 for update description
        // 1 supply change for mint (init from None to Some(0))
        assert_eq!(dooot.len(), 5);
    }

    #[tokio::test]
    async fn invoke_withdraw_confidential_transfer() {
        let message_json = fs::read_to_string("./tests/spl/withdraw-conf.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = TokenTransfer;

        parser
            .invoke(&decoded_txn, &mut dooot, &step_utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_confidential_transfer() {
        let message_json = fs::read_to_string("./tests/spl/confidentialTransfer.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = TokenTransfer;

        parser
            .invoke(&decoded_txn, &mut dooot, &step_utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn init_confidential_fee_config() {
        let message_json =
            fs::read_to_string("./tests/spl/init-confidential-fee-config.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = TokenTransfer;

        parser
            .invoke(&decoded_txn, &mut dooot, &step_utils)
            .await
            .unwrap();
    }
}
