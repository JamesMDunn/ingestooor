use anyhow::{anyhow, Result};

use std::collections::HashSet;
use std::sync::{mpsc::SyncSender, Arc};

use async_trait::async_trait;
use chrono::NaiveDateTime;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use crate::state_source::{AccountProvider, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use step_ingestooor_sdk::schema::{MintMetadataSchema, SchemaTrait};
use step_ingestooor_sdk::utils::spl_ixs::HasAuthority;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::utils::util_fns::{check_token_account_type, TokenAccountType};
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        Schema, SplTokenBalanceSchema, SplTransferSchema, SupplySchema, TokenMissingOwnerSchema,
    },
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
        schema: &mut Vec<Schema>,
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

        let mut local_schema = Vec::new();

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

                    let metadata_row = Schema::MintMetadata(MintMetadataSchema {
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

                    //push these to the real schema vec so they are always first
                    schema.push(metadata_row);
                }

                match &des_ix {
                    TokenParsedInstruction::TokenTransfer(transfer_ix) => {
                        destination_ata = Some(&transfer_ix.destination);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.amount.into();
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenTransferChecked(transfer_ix) => {
                        destination_ata = Some(&transfer_ix.destination);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.token_amount.amount.parse()?;
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenTransferCheckedWithFee(transfer_ix) => {
                        destination_ata = Some(&transfer_ix.destination);
                        source_ata = Some(&transfer_ix.source);
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.get_authority()?.to_string());
                        amount = transfer_ix.token_amount.amount.parse()?;
                        mint = token_account_data.mint;
                    }
                    TokenParsedInstruction::TokenMintTo(mint_ix) => {
                        destination_ata = Some(&mint_ix.account);
                        source_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_ix.amount.into();
                        source = None;
                        mint = mint_ix.mint.clone();
                    }
                    TokenParsedInstruction::TokenMintToChecked(mint_checked) => {
                        destination_ata = Some(&mint_checked.account);
                        source_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_checked.token_amount.amount.parse()?;
                        source = None;
                        mint = mint_checked.mint.clone();
                    }
                    TokenParsedInstruction::TokenBurn(burn_ix) => {
                        source_ata = Some(&burn_ix.account);
                        destination_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(source_ata.unwrap())?;
                        let source_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        source = Some(source_auth);
                        destination = None;
                        amount = burn_ix.amount.into();
                        mint = burn_ix.mint.clone();
                    }
                    TokenParsedInstruction::TokenBurnChecked(burn_ix) => {
                        source_ata = Some(&burn_ix.account);
                        destination_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(source_ata.unwrap())?;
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
                //this transaction, add a schema row for it in a place that tx history looks
                if let Some(dest_auth) = destination.clone() {
                    if !all_accts_in_tx.contains(&dest_auth) {
                        local_schema.push(Schema::TokenMissingOwner(TokenMissingOwnerSchema {
                            time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                            owner_pubkey: dest_auth,
                            signature: decoded_transaction.get_signature().to_owned(),
                        }))
                    }
                }

                let spl_version = get_spl_version_from_program_id(&parsed.program_id);
                let transfer_schema_rows = Schema::SplTransfer(SplTransferSchema {
                    amount,
                    source_pubkey: source.clone(),
                    destination_pubkey: destination.clone(),
                    mint_pubkey: mint.clone(),
                    parent_program,
                    spl_version,
                    tx_id: decoded_transaction.get_signature().to_owned(),
                    time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                });

                local_schema.push(transfer_schema_rows);

                // Record balance values
                if let (Some(ata), Some(owner)) = (source_ata, source) {
                    let balance: Decimal = decoded_transaction
                        .get_post_token_account_balance(ata)?
                        .unwrap_or(0)
                        .into();

                    let balance_schema_rows = Schema::SplTokenBalance(SplTokenBalanceSchema {
                        balance,
                        time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner,
                        token_account_pubkey: ata.clone(),
                        spl_version,
                    });

                    local_schema.push(balance_schema_rows);
                }

                if let (Some(ata), Some(owner)) = (destination_ata, destination) {
                    let balance: Decimal = decoded_transaction
                        .get_post_token_account_balance(ata)?
                        .unwrap_or(0)
                        .into();

                    let balance_schema_rows = Schema::SplTokenBalance(SplTokenBalanceSchema {
                        balance,
                        time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                        mint_pubkey: mint.clone(),
                        owner_pubkey: owner,
                        token_account_pubkey: ata.clone(),
                        spl_version,
                    });

                    local_schema.push(balance_schema_rows);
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

                        let supply_schema_rows = Schema::SupplyChange(SupplySchema {
                            mint,
                            total_supply,
                            circulating_supply,
                            spl_version,
                            block_time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                        });

                        local_schema.push(supply_schema_rows);
                    }
                    _ => {}
                };
            }
        }

        //order the schemas by type to optimize the message count
        local_schema.sort_unstable_by_key(|a| a.get_schema_name());
        schema.append(&mut local_schema);

        Ok(())
    }
}

impl StateSource for TokenTransfer {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) {
        let time = acct_provider.get_block_time();
        let time_stamp = NaiveDateTime::from_timestamp_opt(time, 0).unwrap();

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
                    let balance: u64 = u64::from_le_bytes(acc_data[64..72].try_into().unwrap());
                    if balance == 0 {
                        continue;
                    }

                    let balance_schema_rows = Schema::SplTokenBalance(SplTokenBalanceSchema {
                        balance: Decimal::from(balance),
                        time: time_stamp,
                        mint_pubkey: Pubkey::try_from(&acc_data[0..32]).unwrap().to_string(),
                        owner_pubkey: Pubkey::try_from(&acc_data[32..64]).unwrap().to_string(),
                        token_account_pubkey: account_pubkey.clone(),
                        spl_version,
                    });
                    tx.send(balance_schema_rows).unwrap();
                }
                TokenAccountType::TokenKegMint
                | TokenAccountType::TokenT22Mint
                | TokenAccountType::TokenT22MintWithExtensions => {
                    let supply = u64::from_le_bytes(acc_data[36..44].try_into().unwrap());

                    let supply_row = Schema::SupplyChange(SupplySchema {
                        block_time: time_stamp,
                        circulating_supply: None,
                        mint: account_pubkey.clone(),
                        spl_version,
                        total_supply: supply.into(),
                    });

                    tx.send(supply_row).unwrap();
                }
                _ => continue,
            }
        }
    }

    fn get_name(&self) -> &'static str {
        "TokenTransfer"
    }
}
