use anyhow::{anyhow, Result};
use chrono::{NaiveDateTime, TimeDelta};
use solana_transaction_status::{
    option_serializer::OptionSerializer, parse_accounts::ParsedAccount, UiInnerInstructions,
    UiInstruction, UiParsedInstruction, UiTransactionTokenBalance,
};

use crate::utils::{
    constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
    spl_ixs::SPLParsedInstruction,
    util_fns::{decode_base64_compressed_data, get_parsed_variant, get_stack_height_of_ix},
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FlattenedIxWithIndex<'a> {
    pub instruction: &'a UiInstruction,
    pub is_inner: bool,
    pub stack_height: Option<&'a u32>,
    pub index: u8,
}

#[derive(Debug)]
pub struct GroupedInstruction<'a> {
    pub parent_instruction: FlattenedIxWithIndex<'a>,
    pub involved_instructions: Vec<FlattenedIxWithIndex<'a>>,
}

pub struct TokenAccountInfo {
    pub account_index: u8,
    pub mint: String,
    pub owner: Option<String>,
}

pub enum TransferDirection {
    Send,
    Receive,
}

pub enum TxAccountInfoStage {
    Pre,
    Post,
}

pub trait TransactionLike: Send + Sync {
    // Basic getters for txn objects
    /// In secconds
    fn get_block_time(&self) -> i64;
    fn get_signature(&self) -> &str;
    fn get_outer_instructions(&self) -> &Vec<UiInstruction>;
    fn get_inner_instructions(&self) -> &OptionSerializer<Vec<UiInnerInstructions>>;
    fn get_account_keys(&self) -> &Vec<ParsedAccount>;
    fn get_pre_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>>;
    fn get_post_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>>;
    fn get_pre_datums(&self) -> &Option<Vec<Option<String>>>;
    fn get_post_datums(&self) -> &Option<Vec<Option<String>>>;
    fn get_logs(&self) -> &OptionSerializer<Vec<String>>;

    fn get_blocktime_as_naive_datetime(&self) -> Result<NaiveDateTime> {
        NaiveDateTime::from_timestamp_opt(self.get_block_time(), 0)
            .ok_or_else(|| anyhow!("Invalid block time"))
    }

    /// Can apply a nudge in microseconds
    fn get_blocktime_as_naive_datetime_with_nudge(
        &self,
        nudge_microsecs: i64,
    ) -> Result<NaiveDateTime> {
        let date_time = self.get_blocktime_as_naive_datetime()?;
        let offset = TimeDelta::microseconds(nudge_microsecs);
        Ok(date_time
            .checked_add_signed(offset)
            .expect("Nudge caused the datetime to overflow... Ingestooor is still running "))
    }

    /// Returns an iterator over every instruction in the transaction.
    /// First iterates through the outer instructions, then the inner instructions.
    /// You can check if the instruction you're iterating on is an inner by checking `is_inner`
    /// ```ignore
    /// for ix in transaction.get_flattened_ixs() {
    ///     if (ix.is_inner) {
    ///         // Do something with inner...
    ///     } else {
    ///         // Do something with outer...
    ///     }
    /// }
    /// ```
    fn get_flattened_ixs(&self) -> Box<dyn Iterator<Item = FlattenedIxWithIndex> + '_> {
        let outer_ixs = self
            .get_outer_instructions()
            .iter()
            .enumerate()
            .map(|(idx, ix)| FlattenedIxWithIndex {
                index: idx as u8,
                is_inner: false,
                stack_height: get_stack_height_of_ix(ix),
                instruction: ix,
            });

        if let OptionSerializer::Some(inner_ixs_vec) = &self.get_inner_instructions() {
            let chained = outer_ixs.chain(inner_ixs_vec.iter().flat_map(|inner_ixs| {
                inner_ixs
                    .instructions
                    .iter()
                    .map(|ix| FlattenedIxWithIndex {
                        index: inner_ixs.index,
                        is_inner: true,
                        stack_height: get_stack_height_of_ix(ix),
                        instruction: ix,
                    })
            }));
            Box::new(chained)
        } else {
            Box::new(outer_ixs)
        }
    }

    /// Use get_account_data_after or get_account_data_before
    #[doc(hidden)]
    fn get_acct_data(
        &self,
        account: &str,
        pre_post: TxAccountInfoStage,
    ) -> Result<Option<Vec<u8>>> {
        let sig = self.get_signature();
        let acct_idx = self
            .get_account_keys()
            .iter()
            .position(|a| a.pubkey == *account)
            .ok_or(anyhow!(
                "Account {account} not found in account keys for txn {sig}"
            ))?;

        let datums = match pre_post {
            TxAccountInfoStage::Pre => self.get_pre_datums(),
            TxAccountInfoStage::Post => self.get_post_datums(),
        };
        let datum = datums
            .as_ref()
            .and_then(|datums| datums.get(acct_idx))
            .ok_or(anyhow!(
                "Index {acct_idx} not found in requested datums for txn {sig}"
            ))?;
        if datum.is_none() {
            return Ok(None);
        }

        let datum_string = datum.as_ref().unwrap();

        Ok(Some(decode_base64_compressed_data(datum_string)?))
    }
    fn get_token_account_data_by_key(&self, token_account: &str) -> Result<TokenAccountInfo> {
        let index = self
            .get_account_keys()
            .iter()
            .position(|x| x.pubkey == *token_account)
            .ok_or_else(|| anyhow!("Token account not found in account keys"))?;
        let mut post_balances = &vec![];
        if let OptionSerializer::Some(balances) = self.get_post_token_balances() {
            post_balances = balances;
        }

        let mut pre_balances = &vec![];
        if let OptionSerializer::Some(balances) = self.get_pre_token_balances() {
            pre_balances = balances;
        }

        let account_data = post_balances
            .iter()
            .chain(pre_balances.iter())
            .find(|p| p.account_index == index as u8);
        if let Some(data) = account_data {
            return Ok(TokenAccountInfo {
                account_index: index as u8,
                mint: data.mint.clone(),
                owner: Option::from(data.owner.clone()),
            });
        }

        // Not found in balances, search for temp creations
        for ix in self.get_flattened_ixs() {
            if let UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) = ix.instruction {
                if let Ok(SPLParsedInstruction::TokenInitializeAccount(info)) =
                    serde_json::from_value::<SPLParsedInstruction>(parsed.parsed.clone())
                {
                    if info.info.account == *token_account {
                        return Ok(TokenAccountInfo {
                            account_index: index as u8,
                            mint: info.info.mint,
                            owner: Option::from(info.info.owner),
                        });
                    }
                }
            }
        }

        Err(anyhow!("Token account not found"))
    }
    fn get_token_account_data_by_keys(
        &self,
        token_accounts: Vec<&str>,
    ) -> Vec<Option<TokenAccountInfo>> {
        token_accounts
            .iter()
            .map(|acct| self.get_token_account_data_by_key(acct).ok())
            .collect()
    }

    #[doc(hidden)]
    fn get_token_account_balance(
        &self,
        account: &str,
        pre_post: TxAccountInfoStage,
    ) -> Result<Option<u64>> {
        let acct_idx = self
            .get_account_keys()
            .iter()
            .position(|a| a.pubkey == *account)
            .ok_or(anyhow!(
                "Account {account} not found in account keys for txn {}",
                self.get_signature()
            ))?;
        let balances = match pre_post {
            TxAccountInfoStage::Pre => self.get_pre_token_balances(),
            TxAccountInfoStage::Post => self.get_post_token_balances(),
        };
        let OptionSerializer::Some(balances) = balances else {
            return Err(anyhow!(
                "Requested pre/post balance type not found in tx {}",
                self.get_signature()
            ));
        };
        let token_account_balance =
            match balances.iter().find(|b| b.account_index == acct_idx as u8) {
                Some(b) => Some(b.ui_token_amount.amount.parse()?),
                None => return Ok(None),
            };
        Ok(token_account_balance)
    }
    fn get_pre_token_account_balance(&self, account: &str) -> Result<Option<u64>> {
        self.get_token_account_balance(account, TxAccountInfoStage::Pre)
    }
    fn get_post_token_account_balance(&self, account: &str) -> Result<Option<u64>> {
        self.get_token_account_balance(account, TxAccountInfoStage::Post)
    }
    /// Returns the uncompressed `post_datum` account bytes for a given account key.
    fn get_account_data_after(&self, account: &str) -> Result<Option<Vec<u8>>> {
        self.get_acct_data(account, TxAccountInfoStage::Post)
    }
    /// Returns the uncompressed `pre_datum` account bytes for a given account key.
    fn get_account_data_before(&self, account: &str) -> Result<Option<Vec<u8>>> {
        self.get_acct_data(account, TxAccountInfoStage::Pre)
    }
}

pub fn get_grouped_instructions<F>(
    txn: &impl TransactionLike,
    predicate: F,
) -> Result<Vec<GroupedInstruction>>
where
    F: Fn(&FlattenedIxWithIndex) -> bool,
{
    let mut result: Vec<GroupedInstruction> = vec![];
    for (idx, ix) in txn.get_flattened_ixs().enumerate() {
        if !predicate(&ix) {
            continue;
        }

        let mut matching_ixs: Vec<FlattenedIxWithIndex> = vec![];
        if ix.is_inner {
            let this_stack_height = ix
                .stack_height
                .ok_or_else(|| anyhow!("No stack height present on inner ix???"))?;
            for future_inner_ix in txn.get_flattened_ixs().skip(idx + 1) {
                let stack_height_cmp = future_inner_ix
                    .stack_height
                    .ok_or_else(|| anyhow!("No stack height present on inner ix???"))?;
                if stack_height_cmp <= this_stack_height {
                    break;
                }
                matching_ixs.push(future_inner_ix.clone());
            }
        } else {
            matching_ixs = txn
                .get_flattened_ixs()
                .filter(|v| v.index == idx as u8 && v.is_inner)
                .collect();
        }

        result.push(GroupedInstruction {
            involved_instructions: matching_ixs,
            parent_instruction: ix,
        });
    }

    Ok(result)
}

pub fn get_total_transfer_amounts_for_pubkey(
    txn: &impl TransactionLike,
    ixs: &Vec<FlattenedIxWithIndex>,
    key: &str,
    mint: &str,
    direction: &TransferDirection,
) -> Result<u64> {
    let mut result: u64 = 0;

    for ix in ixs {
        let parsed = get_parsed_variant(ix.instruction);
        if parsed.is_none() {
            continue;
        }
        let parsed = parsed.unwrap();
        if parsed.program_id != TOKEN_PROGRAM_ID && parsed.program_id != TOKEN_2022_PROGRAM_ID {
            continue;
        }

        // If something makes one of these guaranteed, please change to a variable declaration instead of an Option
        let mut cmp_mint: Option<String> = None;
        let mut source: Option<String> = None;
        let mut source_authority: Option<String> = None;
        let mut destination: Option<String> = None;
        let destination_authority: Option<String> = None;
        let transfer_amount: u64;

        // Grab max amount of information we can just from the JSON
        match serde_json::from_value::<SPLParsedInstruction>(parsed.parsed.clone()) {
            Ok(p) => {
                match p {
                    SPLParsedInstruction::TokenBurn(ix) => {
                        cmp_mint = Some(ix.info.mint);
                        source_authority = Some(ix.info.authority);
                        transfer_amount = ix.info.amount;
                    }
                    SPLParsedInstruction::TokenBurnChecked(ix) => {
                        cmp_mint = Some(ix.info.mint);
                        source_authority = Some(ix.info.authority);
                        transfer_amount = ix.info.token_amount.amount.parse()?;
                    }
                    SPLParsedInstruction::TokenMintTo(ix) => {
                        cmp_mint = Some(ix.info.mint);
                        destination = Some(ix.info.account);
                        transfer_amount = ix.info.amount;
                    }
                    SPLParsedInstruction::TokenMintToChecked(ix) => {
                        cmp_mint = Some(ix.info.mint);
                        destination = Some(ix.info.account);
                        transfer_amount = ix.info.token_amount.amount.parse()?;
                    }
                    SPLParsedInstruction::TokenTransfer(ix) => {
                        source_authority = Some(ix.info.authority);
                        source = Some(ix.info.source);
                        destination = Some(ix.info.destination);
                        transfer_amount = ix.info.amount;
                    }
                    SPLParsedInstruction::TokenTransferChecked(ix) => {
                        source_authority = Some(ix.info.authority);
                        source = Some(ix.info.source);
                        destination = Some(ix.info.destination);
                        transfer_amount = ix.info.token_amount.amount.parse()?;
                    }
                    _ => {
                        continue;
                    }
                };

                // Check against existing data.
                // If some requirements not found, then we'll have to go searching in the token account data
                match direction {
                    TransferDirection::Receive => {
                        // For receives we need destination_authority and cmp_mint
                        if let Some((destination_authority, cmp_mint)) =
                            get_missing_ata_info(txn, destination, destination_authority, cmp_mint)?
                        {
                            if cmp_mint != *mint || destination_authority != *key {
                                continue;
                            }

                            result += transfer_amount;
                        }
                    }
                    TransferDirection::Send => {
                        // For sends we need source_authority and cmp_mint
                        if let Some((source_authority, cmp_mint)) =
                            get_missing_ata_info(txn, source, source_authority, cmp_mint)?
                        {
                            if cmp_mint != *mint || source_authority != *key {
                                continue;
                            }

                            result += transfer_amount;
                        }
                    }
                }
            }
            Err(e) => match e.classify() {
                serde_json::error::Category::Data => {
                    continue;
                }
                _ => {
                    return Err(anyhow!("Error parsing token instruction: {:?}", e));
                }
            },
        }
    }

    Ok(result)
}

/// see `get_total_transfer_amounts_for_pubkey`
///
/// returns `(acct_authority: String, cmp_mint: String)`
fn get_missing_ata_info(
    txn: &impl TransactionLike,
    token_account_key: Option<String>,
    authority: Option<String>,
    cmp_mint: Option<String>,
) -> Result<Option<(String, String)>> {
    match (token_account_key, authority, cmp_mint) {
        (_, Some(auth), Some(mint)) => {
            // We have auth and mint already
            Ok(Some((auth, mint)))
        }
        (Some(acct), auth, cmp_mint) => {
            // Possibly no auth or no mint but we have the account key, so go find the info
            let acct_data = txn.get_token_account_data_by_key(&acct)?;

            let auth = auth.unwrap_or(
                acct_data
                    .owner
                    .ok_or_else(|| anyhow!("Missing owner for token account {acct} in tx"))?,
            );

            let cmp_mint = cmp_mint.unwrap_or(acct_data.mint);
            Ok(Some((auth, cmp_mint)))
        }
        (None, _, _) => {
            // No account key and at least one of the other values is None, so we're screwed.
            Ok(None)
        }
    }
}
