use anyhow::{anyhow, Result};

use std::collections::HashSet;
use std::sync::{mpsc::SyncSender, Arc};

use async_trait::async_trait;

use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use step_ingestooor_sdk::dooot::{DoootTrait, MintMetadataDooot};
use step_ingestooor_sdk::utils::spl_ixs::HasAuthority;
use step_ingestooor_sdk::utils::step_utils::StepUtils;

use step_ingestooor_sdk::utils::util_fns::{
    check_token_account_type, convert_blocktime_to_micros, TokenAccountType,
};
use step_ingestooor_sdk::{
    dooot::{Dooot, SplTokenBalanceDooot, SplTransferDooot, SupplyDooot, TokenMissingOwnerDooot},
    rpc::RpcInstance,
    trait_defs::cache::CacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{
        constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
        spl_ixs::TokenParsedInstruction,
        util_fns::{get_program_id_of_ix, get_spl_version_from_program_id, unpack_mint_any_size},
    },
};
use tokio::sync::Mutex;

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
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        //put account keys in a map to check for missing owners
        let all_accts_in_tx: HashSet<String> = decoded_transaction
            .get_account_keys()
            .iter()
            .map(|a| a.pubkey.clone())
            .collect();

        let mut local_dooot = Vec::new();

        for ix in decoded_transaction.get_flattened_ixs() {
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
                let source_ata: Option<&String>;
                let destination_ata: Option<&String>;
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

                    let metadata_row = Dooot::MintMetadata(MintMetadataDooot {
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
                    let metadata_row = Dooot::MintMetadata(MintMetadataDooot {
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

                    let metadata_row = Dooot::MintMetadata(MintMetadataDooot {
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
                    });
                    dooot.push(metadata_row);
                }

                match &des_ix {
                    TokenParsedInstruction::TokenTransfer(transfer_ix) => {
                        let destination_acct = &transfer_ix.destination;
                        destination_ata = Some(destination_acct);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(destination_acct)?;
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
                        destination_ata = Some(destination_acct);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(destination_acct)?;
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
                        destination_ata = Some(destination_acct);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(destination_acct)?;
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
                        destination_ata = Some(destination_acct);
                        source_ata = None;
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(destination_acct)?;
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
                        destination_ata = Some(destination_acct);
                        source_ata = None;
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(destination_acct)?;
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
                        source_ata = Some(source_acct);
                        destination_ata = None;
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(source_acct)?;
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
                        source_ata = Some(source_acct);
                        destination_ata = None;
                        let token_account_data =
                            decoded_transaction.get_token_account_data_by_key(source_acct)?;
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
                    let parent_ix = decoded_transaction
                        .get_outer_instructions()
                        .get(ix.index as usize);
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
                        local_dooot.push(Dooot::TokenMissingOwner(TokenMissingOwnerDooot {
                            time: decoded_transaction.get_block_time(),
                            owner_pubkey: dest_auth,
                            signature: decoded_transaction.get_signature().to_owned(),
                        }))
                    }
                }

                let spl_version = get_spl_version_from_program_id(&parsed.program_id);
                let transfer_dooot_rows = Dooot::SplTransfer(SplTransferDooot {
                    amount,
                    source_pubkey: source.clone(),
                    destination_pubkey: destination.clone(),
                    mint_pubkey: mint.clone(),
                    parent_program,
                    spl_version,
                    tx_id: decoded_transaction.get_signature().to_owned(),
                    time: decoded_transaction.get_block_time(),
                });

                local_dooot.push(transfer_dooot_rows);

                // Record balance values
                if let (Some(ata), Some(owner)) = (source_ata, source) {
                    let balance: Decimal = decoded_transaction
                        .get_post_token_account_balance(ata)?
                        .unwrap_or(0)
                        .into();

                    let balance_dooot_rows = Dooot::SplTokenBalance(SplTokenBalanceDooot {
                        balance,
                        time: decoded_transaction.get_block_time(),
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner,
                        token_account_pubkey: ata.clone(),
                        spl_version,
                    });

                    local_dooot.push(balance_dooot_rows);
                }

                if let (Some(ata), Some(owner)) = (destination_ata, destination) {
                    let balance: Decimal = decoded_transaction
                        .get_post_token_account_balance(ata)?
                        .unwrap_or(0)
                        .into();

                    let balance_dooot_rows = Dooot::SplTokenBalance(SplTokenBalanceDooot {
                        balance,
                        time: decoded_transaction.get_block_time(),
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner,
                        token_account_pubkey: ata.clone(),
                        spl_version,
                    });

                    local_dooot.push(balance_dooot_rows);
                }

                // Do supply change checks
                match &des_ix {
                    TokenParsedInstruction::TokenBurn(_)
                    | TokenParsedInstruction::TokenBurnChecked(_)
                    | TokenParsedInstruction::TokenMintTo(_)
                    | TokenParsedInstruction::TokenMintToChecked(_) => {
                        let total_supply: Decimal;
                        let circulating_supply: Option<Decimal> = None; // None for now, will be calculated later

                        let mint_account_data =
                            decoded_transaction.get_account_data_after(&mint)?;
                        if let Some(account_data) = mint_account_data {
                            let mint_data = unpack_mint_any_size(&account_data)?;
                            total_supply = mint_data.supply.into();
                        } else {
                            // account_data is null by end of txn. Mint was closed most likely. Set supply to 0
                            total_supply = Decimal::from(0);
                        }

                        let supply_dooot_rows = Dooot::SupplyChange(SupplyDooot {
                            mint,
                            total_supply,
                            circulating_supply,
                            spl_version,
                            block_time: decoded_transaction.get_block_time(),
                        });

                        local_dooot.push(supply_dooot_rows);
                    }
                    _ => {}
                };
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

                    let balance_dooot_rows = Dooot::SplTokenBalance(SplTokenBalanceDooot {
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
                    let supply = u64::from_le_bytes(acc_data[36..44].try_into()?);

                    let supply_row = Dooot::SupplyChange(SupplyDooot {
                        block_time: time_stamp,
                        circulating_supply: None,
                        mint: account_pubkey.clone(),
                        spl_version,
                        total_supply: supply.into(),
                    });

                    tx.send(supply_row)?;
                }
                _ => continue,
            }
        }

        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "TokenTransfer"
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use std::{fs, rc::Rc};
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, rpc::RpcInstance,
        structs::simple_mem_cache::SimpleMemCache, trait_defs::cache::CacheLike,
        utils::step_utils::StepUtils,
    };

    use super::*;
    use crate::TokenTransfer;
    #[tokio::test]
    async fn update_field() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let message_json = fs::read_to_string("./tests/spl/update-field.json").unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();

        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = TokenTransfer;

        parser
            .invoke(&decoded_txn, &mut dooot, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        // 3 mint metadata rows, 1 initalize mint for dec, next for metadata, third for update description
        assert_eq!(dooot.len(), 3);
    }
}
