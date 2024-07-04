use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{anyhow, Result};

use async_trait::async_trait;
use rust_decimal::Decimal;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};

use step_ingestooor_sdk::schema::MintMetadataSchema;
use step_ingestooor_sdk::utils::step_utils::StepUtils;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        Schema, SplTokenBalanceSchema, SplTransferSchema, SupplySchema, TokenMissingOwnerSchema,
    },
    trait_defs::cache::CacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{
        constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
        spl_ixs::SPLParsedInstruction,
        util_fns::{get_program_id_of_ix, get_spl_version_from_program_id, unpack_mint_any_size},
    },
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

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

        for ix in decoded_transaction.get_flattened_ixs() {
            if let UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) = ix.instruction {
                if parsed.program_id != TOKEN_PROGRAM_ID
                    && parsed.program_id != TOKEN_2022_PROGRAM_ID
                {
                    continue;
                }
                let des_ix =
                    match serde_json::from_value::<SPLParsedInstruction>(parsed.parsed.clone()) {
                        Ok(des_ix) => des_ix,
                        Err(e) => {
                            match e.classify() {
                                serde_json::error::Category::Data => {
                                    // Valid JSON, etc, but is unknown variant of SPLParsedInstruction, skip
                                    continue;
                                }
                                _ => {
                                    return Err(anyhow!(
                                        "Error deserializing parsed instruction: {}",
                                        e
                                    ));
                                }
                            }
                        }
                    };

                // Transfer values
                let amount: Decimal;
                let source_ata: Option<&String>;
                let destination_ata: Option<&String>;
                let source: Option<String>;
                let destination: Option<String>;
                let mint: String;
                let parent_program: Option<String>;

                // Supply values
                let total_supply: Decimal;
                let circulating_supply: Option<Decimal> = None; // None for now, will be calculated later

                // One off check for new mints, to upsert decimals in db
                if let SPLParsedInstruction::TokenInitializeMint(init_ix) = &des_ix {
                    let new_mint = init_ix.info.mint.clone();
                    let decimals: i16 = init_ix.info.decimals.into();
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
                    });

                    schema.push(metadata_row);
                }

                match &des_ix {
                    SPLParsedInstruction::TokenTransfer(transfer_ix) => {
                        destination_ata = Some(&transfer_ix.info.destination);
                        source_ata = Some(&transfer_ix.info.source);
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.info.authority.clone());
                        amount = transfer_ix.info.amount.into();
                        mint = token_account_data.mint;
                    }
                    SPLParsedInstruction::TokenTransferChecked(transfer_ix) => {
                        destination_ata = Some(&transfer_ix.info.destination);
                        source_ata = Some(&transfer_ix.info.source);
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        source = Some(transfer_ix.info.authority.clone());
                        amount = transfer_ix.info.token_amount.amount.parse()?;
                        mint = token_account_data.mint;
                    }
                    SPLParsedInstruction::TokenMintTo(mint_ix) => {
                        destination_ata = Some(&mint_ix.info.account);
                        source_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_ix.info.amount.into();
                        source = None;
                        mint = mint_ix.info.mint.clone();
                    }
                    SPLParsedInstruction::TokenMintToChecked(mint_checked) => {
                        destination_ata = Some(&mint_checked.info.account);
                        source_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(destination_ata.unwrap())?;
                        let destination_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        destination = Some(destination_auth);
                        amount = mint_checked.info.token_amount.amount.parse()?;
                        source = None;
                        mint = mint_checked.info.mint.clone();
                    }
                    SPLParsedInstruction::TokenBurn(burn_ix) => {
                        source_ata = Some(&burn_ix.info.account);
                        destination_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(source_ata.unwrap())?;
                        let source_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        source = Some(source_auth);
                        destination = None;
                        amount = burn_ix.info.amount.into();
                        mint = burn_ix.info.mint.clone();
                    }
                    SPLParsedInstruction::TokenBurnChecked(burn_ix) => {
                        source_ata = Some(&burn_ix.info.account);
                        destination_ata = None;
                        let token_account_data = decoded_transaction
                            .get_token_account_data_by_key(source_ata.unwrap())?;
                        let source_auth = token_account_data
                            .owner
                            .ok_or_else(|| anyhow!("Token account owner not found"))?;
                        source = Some(source_auth);
                        destination = None;
                        amount = burn_ix.info.token_amount.amount.parse()?;
                        mint = burn_ix.info.mint.clone();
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
                        schema.push(Schema::TokenMissingOwner(TokenMissingOwnerSchema {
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

                schema.push(transfer_schema_rows);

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

                    schema.push(balance_schema_rows);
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

                    schema.push(balance_schema_rows);
                }

                // Do supply change checks
                match &des_ix {
                    SPLParsedInstruction::TokenBurn(_)
                    | SPLParsedInstruction::TokenBurnChecked(_)
                    | SPLParsedInstruction::TokenMintTo(_)
                    | SPLParsedInstruction::TokenMintToChecked(_) => {
                        let mint_account_data =
                            decoded_transaction.get_account_data_after(&mint)?;
                        if let Some(account_data) = mint_account_data {
                            let mint_data = unpack_mint_any_size(&account_data)?;
                            total_supply = mint_data.supply.into();
                        } else {
                            // account_data is null by end of txn. Mint was closed most likely. Set supply to 0
                            total_supply = Decimal::from(0);
                        }
                    }
                    _ => {
                        continue;
                    }
                };

                let supply_schema_rows = Schema::SupplyChange(SupplySchema {
                    mint,
                    total_supply,
                    circulating_supply,
                    spl_version,
                    block_time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                });

                schema.push(supply_schema_rows);
            }
        }
        Ok(())
    }
}
