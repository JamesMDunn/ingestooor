use std::{iter::Peekable, usize, vec};

use anyhow::{anyhow, Result};
use base64::{prelude::BASE64_STANDARD, Engine};
use borsh::BorshDeserialize;
use bytemuck::{Pod, Zeroable};
use chrono::NaiveDateTime;
use regex::Regex;
use serde::Serialize;
use slab_tree::{NodeMut, Tree, TreeBuilder};
use solana_transaction_status::{
    option_serializer::OptionSerializer, parse_accounts::ParsedAccount, UiInnerInstructions,
    UiInstruction, UiParsedInstruction, UiPartiallyDecodedInstruction, UiTransactionTokenBalance,
};
use step_ingestooor_idl_gens::RefFromByteRef;

use crate::utils::{
    constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
    simple_stack::SimpleStack,
    spl_ixs::{get_parsed_token_program_instruction, HasAuthority, TokenParsedInstruction},
    util_fns::{
        decode_base64_compressed_data, get_parsed_variant, get_stack_height_of_ix, zerocopy_data,
    },
};

use super::typed_accounts::{make_accounts_typed, make_accounts_typed_2, AccountTypedPrePost};

#[derive(Clone)]
pub struct AccountDatumIterItem<'a> {
    pub pubkey: &'a str,
    /// Strictly is if `pre_datum != post_datum`.
    ///
    /// Does not consider pre_datum being `None` and post_datum being `Some` due to
    /// geyser config.
    /// This scenario would be `true`
    pub datum_changed: bool,
    pub owner_program: Option<&'a str>,
    pub pre_datum: Option<&'a str>,
    pub post_datum: Option<&'a str>,
}

impl<'a> AccountDatumIterItem<'a> {
    fn unpack_datum(&self, pre_or_post: TxAccountInfoStage) -> Result<Option<Vec<u8>>> {
        let datum = match pre_or_post {
            TxAccountInfoStage::Pre => self.pre_datum,
            TxAccountInfoStage::Post => self.post_datum,
        };

        datum.map(decode_base64_compressed_data).transpose()
    }

    pub fn unpack_post_datum(&self) -> Result<Option<Vec<u8>>> {
        self.unpack_datum(TxAccountInfoStage::Post)
    }

    pub fn unpack_pre_datum(&self) -> Result<Option<Vec<u8>>> {
        self.unpack_datum(TxAccountInfoStage::Pre)
    }
}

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

impl TransferDirection {
    pub fn opposite(&self) -> Self {
        match self {
            TransferDirection::Send => TransferDirection::Receive,
            TransferDirection::Receive => TransferDirection::Send,
        }
    }
}

pub enum TxAccountInfoStage {
    Pre,
    Post,
}

pub trait TransactionLike: Send + Sync + Serialize {
    // Basic getters for txn objects

    /// NaiveDateTime of block time + slots in same second * 0.1s + tx index_in_block as micros
    fn get_block_time(&self) -> NaiveDateTime;
    fn get_slot(&self) -> u64;
    fn get_signature(&self) -> &str;
    fn get_outer_instructions(&self) -> &Vec<UiInstruction>;
    fn get_inner_instructions(&self) -> &OptionSerializer<Vec<UiInnerInstructions>>;
    fn get_account_keys(&self) -> &Vec<ParsedAccount>;
    fn get_pre_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>>;
    fn get_post_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>>;
    fn get_pre_datums(&self) -> &Option<Vec<Option<String>>>;
    fn get_post_datums(&self) -> &Option<Vec<Option<String>>>;
    fn get_logs(&self) -> &OptionSerializer<Vec<String>>;
    fn get_post_owners(&self) -> &Option<Vec<Option<String>>>;

    // Util fns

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
    fn get_flattened_ixs(&self) -> Box<dyn Iterator<Item = FlattenedIxWithIndex> + Send + '_> {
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

        if let OptionSerializer::Some(inner_ixs_vec) = self.get_inner_instructions() {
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

    #[inline]
    fn get_non_parsed_program_ixs<'a>(
        &'a self,
        program_pubkey: &'a str,
    ) -> impl Iterator<Item = &UiPartiallyDecodedInstruction> {
        self.get_flattened_ixs()
            .filter_map(move |ix| match ix.instruction {
                &UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ref ix)) => {
                    if ix.program_id == program_pubkey {
                        Some(ix)
                    } else {
                        None
                    }
                }
                _ => None,
            })
    }

    /// Returns a tree of the transaction's instructions.
    ///
    /// This includes the full nested tree structure of inner txs with the proper
    /// parents using their call stacks.
    /// The root node is None, and the children are all Some(_). Thus, you can safely unwrap any node that has a parent.
    fn get_ix_tree(&self) -> Result<Tree<Option<&UiInstruction>>> {
        let mut tree = TreeBuilder::new().with_root(None).build();
        let mut root = tree.root_mut().unwrap();

        let outer_ixs = self.get_outer_instructions().iter().enumerate();

        let mut inner_ixs = match self.get_inner_instructions() {
            OptionSerializer::Some(inner_ixs_vec) => inner_ixs_vec.iter(),
            _ => [].iter(),
        };

        //popped out into a function to allow recursion
        fn process_inner<'a>(
            node: &mut NodeMut<Option<&'a UiInstruction>>,
            stack_depth: u32,
            inner_ixs: &mut Peekable<impl Iterator<Item = &'a UiInstruction>>,
        ) -> Result<()> {
            let stack_depth_to_process = stack_depth + 1;
            loop {
                let curr_ix = inner_ixs.peek();
                if curr_ix.is_none() {
                    //actually iterate to move the cursor forward to the None
                    _ = inner_ixs.next();
                    break;
                }
                let curr_ix_stack_depth =
                    *get_stack_height_of_ix(curr_ix.unwrap()).ok_or_else(|| {
                        anyhow!("Raydium process_inner - No stack height present on inner ix?")
                    })?;
                match curr_ix_stack_depth.cmp(&stack_depth_to_process) {
                    //this is a child, so we append it
                    std::cmp::Ordering::Equal => {
                        //actually iterate the inner because we're consuming it
                        let curr_ix = inner_ixs.next();
                        _ = node.append(curr_ix);
                    }
                    //this is a grandchild, so we recurse
                    std::cmp::Ordering::Greater => {
                        //unwrap is safe because we know we have a child
                        let mut last_node = node.last_child().unwrap();
                        //recurse
                        process_inner(&mut last_node, stack_depth_to_process, inner_ixs)?;
                    }
                    //this is a sibling or uncle, so we break
                    std::cmp::Ordering::Less => {
                        break;
                    }
                }
            }
            Ok(())
        }

        //setup to manually iterate the inners
        let mut curr_inners = inner_ixs.next();
        //loop
        for (idx, ix) in outer_ixs {
            let mut node = root.append(Some(ix));
            if curr_inners.is_some_and(|a| a.index == idx as u8) {
                process_inner(
                    &mut node,
                    1,
                    &mut curr_inners.unwrap().instructions.iter().peekable(),
                )?;
                //inner processed, iterate to next one
                curr_inners = inner_ixs.next();
            }
        }
        Ok(tree)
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
            let Some(info) = get_parsed_token_program_instruction(ix.instruction)? else {
                continue;
            };
            if let TokenParsedInstruction::TokenInitializeAccount(info) = info {
                if info.account == *token_account {
                    return Ok(TokenAccountInfo {
                        account_index: index as u8,
                        mint: info.mint,
                        owner: Some(info.owner),
                    });
                }
            }
        }

        Err(anyhow!("Token account not found"))
    }

    #[inline]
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

    #[inline]
    fn get_pre_token_account_balance(&self, account: &str) -> Result<Option<u64>> {
        self.get_token_account_balance(account, TxAccountInfoStage::Pre)
    }

    #[inline]
    fn get_post_token_account_balance(&self, account: &str) -> Result<Option<u64>> {
        self.get_token_account_balance(account, TxAccountInfoStage::Post)
    }

    /// Returns the uncompressed `post_datum` account bytes for a given account key.
    #[inline]
    fn get_account_data_after(&self, account: &str) -> Result<Option<Vec<u8>>> {
        self.get_acct_data(account, TxAccountInfoStage::Post)
    }

    /// Returns the uncompressed `pre_datum` account bytes for a given account key.
    #[inline]
    fn get_account_data_before(&self, account: &str) -> Result<Option<Vec<u8>>> {
        self.get_acct_data(account, TxAccountInfoStage::Pre)
    }

    fn get_account_data_parsed_zerocopy<T: Pod + Zeroable>(
        &self,
        account_pubkey: &str,
        account_context: &str,
        ix_context: &str,
        pre_post: TxAccountInfoStage,
        disc_offset: Option<usize>,
    ) -> Result<Box<T>> {
        let data = match pre_post {
            TxAccountInfoStage::Pre => self.get_account_data_before(account_pubkey),
            TxAccountInfoStage::Post => self.get_account_data_after(account_pubkey),
        };
        let data = data?.ok_or_else(|| {
            anyhow!(
                "{} data not found in {}: {}",
                account_context,
                ix_context,
                account_pubkey
            )
        })?;
        zerocopy_data(data, disc_offset)
    }

    fn get_account_data_parsed_borsh<T: BorshDeserialize>(
        &self,
        account_pubkey: &str,
        account_context: &str,
        ix_context: &str,
        pre_post: TxAccountInfoStage,
        custom_disc: Option<usize>,
    ) -> Result<T> {
        let data = match pre_post {
            TxAccountInfoStage::Pre => self.get_account_data_before(account_pubkey),
            TxAccountInfoStage::Post => self.get_account_data_after(account_pubkey),
        };
        let data = data?.ok_or_else(|| {
            anyhow!(
                "{} data not found in {}: {}",
                account_context,
                ix_context,
                account_pubkey
            )
        })?;

        let parsed_data = T::try_from_slice(&data[custom_disc.unwrap_or(8)..]).map_err(|e| {
            anyhow!(
                "Failed to parse {} data in {}: {}",
                account_context,
                ix_context,
                e
            )
        })?;
        Ok(parsed_data)
    }

    fn get_post_balances(&self) -> &Vec<u64>;
    fn get_pre_balances(&self) -> &Vec<u64>;

    #[inline]
    fn iter_accounts(&self) -> impl Iterator<Item = AccountDatumIterItem> + '_ {
        let keys = self.get_account_keys();
        let pre_dat = self.get_pre_datums().as_ref();
        let post_dat = self.get_post_datums().as_ref();
        let owners = self.get_post_owners().as_ref();

        // `keys` will always be guaranteed to be the longest (or eq) array with valid entries,
        // Enumerate that and use `get`
        let iter = keys.iter().enumerate().map(move |(idx, acc)| {
            let pubkey = &acc.pubkey;
            let pre_datum = pre_dat.and_then(|v| v.get(idx)).and_then(|o| o.as_deref());
            let post_datum = post_dat.and_then(|v| v.get(idx)).and_then(|o| o.as_deref());
            let owner = owners.and_then(|v| v.get(idx)).and_then(|o| o.as_deref());

            AccountDatumIterItem {
                pubkey,
                pre_datum,
                post_datum,
                owner_program: owner,
                datum_changed: pre_datum != post_datum, // Eq on `Option` does, in fact, check Eq on inner values!
            }
        });

        iter
    }

    fn get_accounts_typed<'a, T>(&'a self) -> Result<Vec<AccountTypedPrePost<'a, T>>>
    where
        T: step_ingestooor_idl_gens::Discriminatable + 'a,
        T: RefFromByteRef,
    {
        make_accounts_typed(self.iter_accounts())
    }

    #[allow(clippy::type_complexity)]
    fn get_accounts_typed_2<'a, T1, T2>(
        &'a self,
    ) -> Result<(
        Vec<AccountTypedPrePost<'a, T1>>,
        Vec<AccountTypedPrePost<'a, T2>>,
    )>
    where
        T1: step_ingestooor_idl_gens::Discriminatable + 'a,
        T1: RefFromByteRef,
        T2: step_ingestooor_idl_gens::Discriminatable + 'a,
        T2: RefFromByteRef,
    {
        make_accounts_typed_2(self.iter_accounts())
    }

    fn get_program_events_from_logs(&self, program_id: &str) -> Vec<Vec<u8>> {
        let logs = self.get_logs();
        let OptionSerializer::Some(logs) = logs else {
            return vec![];
        };

        let mut program_stack: SimpleStack<&str> = SimpleStack::new();
        let mut events: Vec<Vec<u8>> = Vec::new();

        for log in logs {
            let handle_log_data = handle_log(&program_stack, log, program_id);
            if let Some(event) = handle_log_data.event {
                events.push(event);
            }
            if let Some(new_program) = handle_log_data.new_program {
                program_stack.push(new_program);
            }
            if handle_log_data.did_pop {
                program_stack.pop();
            }
        }

        events
    }
}

impl FlattenedIxWithIndex<'_> {
    pub fn get_ix_program_id<'a>(&'a self, parent_tx: &'a impl TransactionLike) -> &'a String {
        match self.instruction {
            UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) => &parsed.program_id,
            UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(part_deco)) => {
                &part_deco.program_id
            }
            UiInstruction::Compiled(ref ix) => {
                &parent_tx.get_account_keys()[ix.program_id_index as usize].pubkey
            }
        }
    }
    pub fn get_ix_parent_program_id<'a>(
        &'a self,
        parent_tx: &'a impl TransactionLike,
    ) -> Option<&'a String> {
        if self.is_inner {
            let parent_ix = &parent_tx.get_outer_instructions()[self.index as usize];
            match parent_ix {
                UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) => {
                    Some(&parsed.program_id)
                }
                UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(part_deco)) => {
                    Some(&part_deco.program_id)
                }
                UiInstruction::Compiled(compiled) => {
                    Some(&parent_tx.get_account_keys()[compiled.program_id_index as usize].pubkey)
                }
            }
        } else {
            None
        }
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
    ixs: &[FlattenedIxWithIndex],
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
        match serde_json::from_value::<TokenParsedInstruction>(parsed.parsed.clone())? {
            TokenParsedInstruction::TokenBurn(ix) => {
                source_authority = Some(ix.get_authority()?.to_string());
                cmp_mint = Some(ix.mint);
                transfer_amount = ix.amount;
            }
            TokenParsedInstruction::TokenBurnChecked(ix) => {
                source_authority = Some(ix.get_authority()?.to_string());
                cmp_mint = Some(ix.mint);
                transfer_amount = ix.token_amount.amount.parse()?;
            }
            TokenParsedInstruction::TokenMintTo(ix) => {
                cmp_mint = Some(ix.mint);
                destination = Some(ix.account);
                transfer_amount = ix.amount;
            }
            TokenParsedInstruction::TokenMintToChecked(ix) => {
                cmp_mint = Some(ix.mint);
                destination = Some(ix.account);
                transfer_amount = ix.token_amount.amount.parse()?;
            }
            TokenParsedInstruction::TokenTransfer(ix) => {
                source_authority = Some(ix.get_authority()?.to_string());
                source = Some(ix.source);
                destination = Some(ix.destination);
                transfer_amount = ix.amount;
            }
            TokenParsedInstruction::TokenTransferChecked(ix) => {
                source_authority = Some(ix.get_authority()?.to_string());
                source = Some(ix.source);
                destination = Some(ix.destination);
                transfer_amount = ix.token_amount.amount.parse()?;
            }
            _ => {
                continue;
            }
        }

        // Check against existing data.
        // If some requirements not found, then we'll have to go searching in the token account data
        let (token_account_key, authority) = match direction {
            TransferDirection::Receive => (destination, destination_authority),
            TransferDirection::Send => (source, source_authority),
        };

        if let Some((auth, cmp_mint)) =
            get_missing_ata_info(txn, token_account_key, authority, cmp_mint)?
        {
            if cmp_mint != *mint || auth != *key {
                continue;
            }

            result += transfer_amount;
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

// Ripped from https://github.com/coral-xyz/anchor/blob/v0.29.0/ts/packages/anchor/src/program/event.ts#L183

const PROGRAM_LOG: &str = "Program log: ";
const PROGRAM_DATA: &str = "Program data: ";
const PROGRAM_LOG_START_INDEX: usize = PROGRAM_LOG.len();
const PROGRAM_DATA_START_INDEX: usize = PROGRAM_DATA.len();

struct HandleLogData<'a> {
    event: Option<Vec<u8>>,
    new_program: Option<&'a str>,
    did_pop: bool,
}

fn handle_log<'a>(stack: &SimpleStack<&str>, log: &str, program_id: &'a str) -> HandleLogData<'a> {
    if stack.length() > 0 && stack.current().unwrap() == &program_id {
        return handle_program_log(log, program_id);
    } else {
        return handle_system_log(log, program_id);
    }
}

fn handle_program_log<'a>(log: &str, program_id: &'a str) -> HandleLogData<'a> {
    let log_str;
    if log.starts_with(PROGRAM_LOG) {
        log_str = &log[PROGRAM_LOG_START_INDEX..];
    } else if log.starts_with(PROGRAM_DATA) {
        log_str = &log[PROGRAM_DATA_START_INDEX..];
    } else {
        return handle_system_log(log, program_id); // handle_system_log stuff
    }

    let event = BASE64_STANDARD.decode(log_str).ok();

    HandleLogData {
        event,
        new_program: None,
        did_pop: false,
    }
}

fn handle_system_log<'a>(log: &str, program_id: &'a str) -> HandleLogData<'a> {
    let log_start = log.split(':').next().unwrap();
    let success_regex = Regex::new(r"Program (.*) success").unwrap();

    if success_regex.is_match(log_start) {
        HandleLogData {
            event: None,
            new_program: None,
            did_pop: true,
        }
    } else if log_start.starts_with(&format!("Program {program_id} invoke")) {
        HandleLogData {
            event: None,
            new_program: Some(program_id),
            did_pop: false,
        }
    } else if log_start.contains("invoke") {
        HandleLogData {
            event: None,
            new_program: Some("cpi"), // Any string, doesn't matter
            did_pop: false,
        }
    } else {
        HandleLogData {
            event: None,
            new_program: None,
            did_pop: false,
        }
    }
}

#[cfg(test)]
mod tests {
    //! What do we need to test?:
    //!
    //! - get_flattened_ixs is properly ordered
    //! - get_token_account_data_by_key locates a token account
    //! - get_grouped_instructions properly groups
    //! - get_total_transfer_amounts_for_pubkey gets proper ins and outs
    //! - get_missing_ata_info finds missing info
    //!
    //! What should the transaction be, that does all of this?
    //!
    //! - One info-complete swap as outer, calling inner txfers
    //! - Another swap (inner) with an intermediate OUT token account, that gets sent to a different location after the swap
    use serde_json::json;
    use solana_account_decoder::parse_token::UiTokenAmount;
    use solana_transaction_status::{
        parse_instruction::ParsedInstruction, UiPartiallyDecodedInstruction,
    };
    use std::vec;

    use crate::utils::{
        spl_ixs::TokenInitializeAccountIx, util_fns::get_partially_decoded_variant,
    };

    use super::*;

    // These don't have to be valid `Pubkey`s for these tests
    const SWAP_PROGRAM_ID: &str = "swap_program";
    const SWAP_IX_DATA: &str = "swap_data";

    const ALICE_PUBKEY: &str = "alice";
    const ALICE_ATA_A_PUBKEY: &str = "alice_ata_a";
    const ALICE_ATA_B_PUBKEY: &str = "alice_ata_b";

    const SWAP_POOL_PUBKEY: &str = "swap_pool";
    const SWAP_POOL_ATA_A_PUBKEY: &str = "swap_pool_ata_A";
    const SWAP_POOL_ATA_B_PUBKEY: &str = "swap_pool_ata_B";

    const BOB_PUBKEY: &str = "bob";
    // This will be the temp token account created by the swap
    const BOB_ATA_A_PUBKEY: &str = "bob_ata_a";
    const BOB_ATA_B_PUBKEY: &str = "bob_ata_b";

    const TOKEN_A_MINT: &str = "token_A";
    const TOKEN_B_MINT: &str = "token_B";

    #[derive(Serialize)]
    struct UtilFuncsTestTransaction {
        account_keys: Vec<ParsedAccount>,
        pre_token_balances: OptionSerializer<Vec<UiTransactionTokenBalance>>,
        post_token_balances: OptionSerializer<Vec<UiTransactionTokenBalance>>,
        outers: Vec<UiInstruction>,
        inners: OptionSerializer<Vec<UiInnerInstructions>>,
        pre_balances: Vec<u64>,
        post_balances: Vec<u64>,
    }

    impl UtilFuncsTestTransaction {
        fn new() -> Self {
            // Build the first, info complete swap, which is between Alice and the swap pool
            let complete_swap_outer = UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(
                UiPartiallyDecodedInstruction {
                    accounts: vec![],
                    data: SWAP_IX_DATA.into(),
                    program_id: SWAP_PROGRAM_ID.into(),
                    stack_height: None,
                },
            ));
            let complete_swap_inner = UiInnerInstructions {
                index: 0,
                instructions: vec![
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(ParsedInstruction {
                        program_id: TOKEN_PROGRAM_ID.into(),
                        program: TOKEN_PROGRAM_ID.into(),
                        stack_height: Some(2),
                        parsed: json!({
                            "info": {
                                "authority": ALICE_PUBKEY,
                                "destination": SWAP_POOL_ATA_A_PUBKEY,
                                "source": ALICE_ATA_A_PUBKEY,
                                "amount": "100",
                            },
                            "type": "transfer",
                        }),
                    })),
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(ParsedInstruction {
                        program_id: TOKEN_PROGRAM_ID.into(),
                        program: TOKEN_PROGRAM_ID.into(),
                        stack_height: Some(2),
                        parsed: json!({
                            "info": {
                                "authority": SWAP_POOL_PUBKEY,
                                "destination": ALICE_ATA_B_PUBKEY,
                                "source": SWAP_POOL_ATA_B_PUBKEY,
                                "amount": "20",
                            },
                            "type": "transfer",
                        }),
                    })),
                ],
            };

            // Build the second, incomplete swap, which is between Bob and the swap pool
            let incomplete_dummy_outer = UiInstruction::Parsed(
                UiParsedInstruction::PartiallyDecoded(UiPartiallyDecodedInstruction {
                    accounts: vec![],
                    data: String::from("dummy_outer_swap_data"),
                    program_id: SWAP_PROGRAM_ID.into(),
                    stack_height: None,
                }),
            );
            let incomplete_swap_inner = UiInnerInstructions {
                index: 1,
                instructions: vec![
                    // Temp creation
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(ParsedInstruction {
                        parsed: json!({
                            "info": TokenInitializeAccountIx {
                                account: BOB_ATA_A_PUBKEY.into(),
                                mint: TOKEN_A_MINT.into(),
                                owner: BOB_PUBKEY.into(),
                            },
                            "type": "initializeAccount3".to_string(),
                        }),
                        program_id: TOKEN_PROGRAM_ID.into(),
                        program: TOKEN_PROGRAM_ID.into(),
                        stack_height: Some(2),
                    })),
                    // Swap parent inner
                    UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(
                        UiPartiallyDecodedInstruction {
                            accounts: vec![],
                            data: SWAP_IX_DATA.into(),
                            program_id: SWAP_PROGRAM_ID.into(),
                            stack_height: Some(2),
                        },
                    )),
                    // Token transfers within inner swap
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(ParsedInstruction {
                        program_id: TOKEN_PROGRAM_ID.into(),
                        program: TOKEN_PROGRAM_ID.into(),
                        stack_height: Some(3),
                        parsed: json!({
                            "info": {
                                "authority": BOB_PUBKEY,
                                "destination": SWAP_POOL_ATA_A_PUBKEY,
                                "source": BOB_ATA_A_PUBKEY,
                                "amount": "420",
                            },
                            "type": "transfer",
                        }),
                    })),
                    UiInstruction::Parsed(UiParsedInstruction::Parsed(ParsedInstruction {
                        program_id: TOKEN_PROGRAM_ID.into(),
                        program: TOKEN_PROGRAM_ID.into(),
                        stack_height: Some(3),
                        parsed: json!({
                            "info": {
                                "authority": SWAP_POOL_PUBKEY,
                                "destination": BOB_ATA_B_PUBKEY,
                                "source": SWAP_POOL_ATA_B_PUBKEY,
                                "amount": "69",
                            },
                            "type": "transfer",
                        }),
                    })),
                ],
            };

            Self {
                account_keys: vec![
                    // Alice's ATA at index 0,
                    // Bob's ATA at index 1
                    ParsedAccount {
                        pubkey: ALICE_ATA_A_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                    ParsedAccount {
                        pubkey: BOB_ATA_A_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                    ParsedAccount {
                        pubkey: ALICE_ATA_B_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                    ParsedAccount {
                        pubkey: BOB_ATA_B_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                    ParsedAccount {
                        pubkey: SWAP_POOL_ATA_B_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                    ParsedAccount {
                        pubkey: SWAP_POOL_ATA_A_PUBKEY.into(),
                        signer: true,
                        writable: true,
                        source: None,
                    },
                ],
                outers: vec![complete_swap_outer, incomplete_dummy_outer],
                inners: OptionSerializer::Some(vec![complete_swap_inner, incomplete_swap_inner]),
                pre_token_balances: OptionSerializer::Some(vec![]), // No need for pre balances
                post_token_balances: OptionSerializer::Some(vec![
                    UiTransactionTokenBalance {
                        account_index: 0,
                        mint: TOKEN_A_MINT.into(),
                        owner: OptionSerializer::Some(ALICE_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "100".into(),
                            decimals: 0,
                            ui_amount: Some(100.0),
                            ui_amount_string: "100".into(),
                        },
                    },
                    UiTransactionTokenBalance {
                        account_index: 1,
                        mint: TOKEN_A_MINT.into(),
                        owner: OptionSerializer::Some(BOB_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "420".into(),
                            decimals: 0,
                            ui_amount: Some(420.0),
                            ui_amount_string: "420".into(),
                        },
                    },
                    UiTransactionTokenBalance {
                        account_index: 2,
                        mint: TOKEN_B_MINT.into(),
                        owner: OptionSerializer::Some(ALICE_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "100".into(),
                            decimals: 0,
                            ui_amount: Some(100.0),
                            ui_amount_string: "100".into(),
                        },
                    },
                    UiTransactionTokenBalance {
                        account_index: 3,
                        mint: TOKEN_B_MINT.into(),
                        owner: OptionSerializer::Some(BOB_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "69".into(),
                            decimals: 0,
                            ui_amount: Some(69.0),
                            ui_amount_string: "69".into(),
                        },
                    },
                    UiTransactionTokenBalance {
                        account_index: 4,
                        mint: TOKEN_A_MINT.into(),
                        owner: OptionSerializer::Some(SWAP_POOL_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "20".into(),
                            decimals: 0,
                            ui_amount: Some(20.0),
                            ui_amount_string: "20".into(),
                        },
                    },
                    UiTransactionTokenBalance {
                        account_index: 5,
                        mint: TOKEN_B_MINT.into(),
                        owner: OptionSerializer::Some(SWAP_POOL_PUBKEY.into()),
                        program_id: OptionSerializer::Some(TOKEN_PROGRAM_ID.into()),
                        ui_token_amount: UiTokenAmount {
                            amount: "69".into(),
                            decimals: 0,
                            ui_amount: Some(69.0),
                            ui_amount_string: "69".into(),
                        },
                    },
                ]),
                post_balances: vec![100, 420, 100, 69, 20, 69],
                pre_balances: vec![],
            }
        }
    }

    impl TransactionLike for UtilFuncsTestTransaction {
        fn get_block_time(&self) -> NaiveDateTime {
            unimplemented!()
        }

        fn get_slot(&self) -> u64 {
            unimplemented!()
        }

        fn get_signature(&self) -> &str {
            "test_sig"
        }

        fn get_outer_instructions(&self) -> &Vec<UiInstruction> {
            &self.outers
        }

        fn get_inner_instructions(&self) -> &OptionSerializer<Vec<UiInnerInstructions>> {
            &self.inners
        }

        fn get_account_keys(&self) -> &Vec<ParsedAccount> {
            &self.account_keys
        }

        fn get_pre_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>> {
            &self.pre_token_balances
        }

        fn get_post_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>> {
            &self.post_token_balances
        }

        fn get_pre_balances(&self) -> &Vec<u64> {
            unimplemented!()
        }

        fn get_post_balances(&self) -> &Vec<u64> {
            unimplemented!()
        }

        fn get_pre_datums(&self) -> &Option<Vec<Option<String>>> {
            unimplemented!()
        }

        fn get_post_datums(&self) -> &Option<Vec<Option<String>>> {
            unimplemented!()
        }

        fn get_logs(&self) -> &OptionSerializer<Vec<String>> {
            unimplemented!()
        }

        fn get_post_owners(&self) -> &Option<Vec<Option<String>>> {
            unimplemented!()
        }
    }

    /// Check if the flattened ixs are ordered properly
    /// - First, the outer instructions
    /// - Then, the inner instructions
    #[test]
    fn get_flattened_ixs_ordering_and_items() {
        let txn = UtilFuncsTestTransaction::new();
        let ixs = txn.get_flattened_ixs().collect::<Vec<_>>();

        assert_eq!(ixs.len(), 8);
        assert!(!ixs[0].is_inner);
        assert_eq!(ixs[0].index, 0);
        assert!(!ixs[1].is_inner);
        assert_eq!(ixs[1].index, 1);
        let all_next_are_inner = ixs[2..].iter().all(|ix| ix.is_inner);
        assert!(all_next_are_inner);

        let next_2_are_swap_0 = ixs[2..4].iter().all(|ix| ix.index == 0);
        assert!(next_2_are_swap_0);

        let next_4_are_swap_1 = ixs[4..8].iter().all(|ix| ix.index == 1);
        assert!(next_4_are_swap_1);
    }

    #[test]
    fn get_token_account_data_by_key_can_locate_in_balances() {
        let txn = UtilFuncsTestTransaction::new();
        let acct_info = txn
            .get_token_account_data_by_key(ALICE_ATA_A_PUBKEY)
            .unwrap();

        assert_eq!(acct_info.account_index, 0);
        assert_eq!(acct_info.mint, TOKEN_A_MINT);
        assert_eq!(acct_info.owner, Some(ALICE_PUBKEY.into()));
    }

    #[test]
    fn get_token_account_data_by_key_looks_for_creations() {
        let txn = UtilFuncsTestTransaction::new();
        let acct_info = txn.get_token_account_data_by_key(BOB_ATA_A_PUBKEY).unwrap();

        assert_eq!(acct_info.account_index, 1);
        assert_eq!(acct_info.mint, TOKEN_A_MINT);
        assert_eq!(acct_info.owner, Some(BOB_PUBKEY.into()));
    }

    #[test]
    fn group_and_isolate_swaps() {
        let txn = UtilFuncsTestTransaction::new();
        let grouped = get_grouped_instructions(&txn, |ix| {
            let Some(partial) = get_partially_decoded_variant(ix.instruction) else {
                return false;
            };

            partial.data == SWAP_IX_DATA
        })
        .expect("Bad testing txn");

        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].involved_instructions.len(), 2);
        assert_eq!(grouped[1].involved_instructions.len(), 2); // Still only 2 ixs for the inner swap

        let all_parent_ixs_have_matching_data = grouped.iter().all(|group| {
            let parent_data =
                get_partially_decoded_variant(group.parent_instruction.instruction).unwrap();
            parent_data.data == SWAP_IX_DATA
        });

        assert!(all_parent_ixs_have_matching_data);

        let all_complete_swap_inners_are_transfers =
            grouped[0].involved_instructions.iter().all(|ix| {
                let parsed = get_parsed_variant(ix.instruction).unwrap();

                match serde_json::from_value::<TokenParsedInstruction>(parsed.parsed.clone()) {
                    Ok(TokenParsedInstruction::TokenTransfer(_)) => true,
                    _ => false,
                }
            });

        assert!(all_complete_swap_inners_are_transfers);

        let all_incomplete_swap_inners_are_transfers =
            grouped[1].involved_instructions.iter().all(|ix| {
                let parsed = get_parsed_variant(ix.instruction).unwrap();

                match serde_json::from_value::<TokenParsedInstruction>(parsed.parsed.clone()) {
                    Ok(TokenParsedInstruction::TokenTransfer(_)) => true,
                    _ => false,
                }
            });

        assert!(all_incomplete_swap_inners_are_transfers);
    }

    #[test]
    fn amount_by_pubkey_match() {
        let txn = UtilFuncsTestTransaction::new();
        let ixs = txn.get_flattened_ixs().collect::<Vec<_>>();

        let alice_in = get_total_transfer_amounts_for_pubkey(
            &txn,
            &ixs,
            ALICE_PUBKEY,
            TOKEN_A_MINT,
            &TransferDirection::Send,
        )
        .unwrap();
        let alice_out = get_total_transfer_amounts_for_pubkey(
            &txn,
            &ixs,
            ALICE_PUBKEY,
            TOKEN_B_MINT,
            &TransferDirection::Receive,
        )
        .unwrap();
        let bob_in = get_total_transfer_amounts_for_pubkey(
            &txn,
            &ixs,
            BOB_PUBKEY,
            TOKEN_A_MINT,
            &TransferDirection::Send,
        )
        .unwrap();
        let bob_out = get_total_transfer_amounts_for_pubkey(
            &txn,
            &ixs,
            BOB_PUBKEY,
            TOKEN_B_MINT,
            &TransferDirection::Receive,
        )
        .unwrap();

        assert_eq!(alice_in, 100);
        assert_eq!(alice_out, 20);
        assert_eq!(bob_in, 420);
        assert_eq!(bob_out, 69);
    }

    #[test]
    fn check_program_event_parsing() -> Result<()> {
        let logs: Vec<String> = vec![
          "Program ComputeBudget111111111111111111111111111111 invoke [1]".into(),
          "Program ComputeBudget111111111111111111111111111111 success".into(),
          "Program ComputeBudget111111111111111111111111111111 invoke [1]".into(),
          "Program ComputeBudget111111111111111111111111111111 success".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB invoke [1]".into(),
          "Program log: Instruction: Stake".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA invoke [2]".into(),
          "Program log: Instruction: MintTo".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA consumed 4500 of 166221 compute units".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA success".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA invoke [2]".into(),
          "Program log: Instruction: Transfer".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA consumed 4645 of 158848 compute units".into(),
          "Program TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA success".into(),
          "Program data: mFK8y42ZJnWvpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDavpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDg=".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB consumed 52030 of 199700 compute units".into(),
          "Program Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB success".into()
        ];

        #[derive(Serialize)]
        struct TestTxn {
            logs: OptionSerializer<Vec<String>>,
        }

        impl TransactionLike for TestTxn {
            fn get_block_time(&self) -> NaiveDateTime {
                todo!()
            }

            fn get_slot(&self) -> u64 {
                todo!()
            }

            fn get_signature(&self) -> &str {
                todo!()
            }

            fn get_outer_instructions(&self) -> &Vec<UiInstruction> {
                todo!()
            }

            fn get_inner_instructions(&self) -> &OptionSerializer<Vec<UiInnerInstructions>> {
                todo!()
            }

            fn get_account_keys(&self) -> &Vec<ParsedAccount> {
                todo!()
            }

            fn get_pre_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>> {
                todo!()
            }

            fn get_post_token_balances(&self) -> &OptionSerializer<Vec<UiTransactionTokenBalance>> {
                todo!()
            }

            fn get_pre_datums(&self) -> &Option<Vec<Option<String>>> {
                todo!()
            }

            fn get_post_datums(&self) -> &Option<Vec<Option<String>>> {
                todo!()
            }

            fn get_logs(&self) -> &OptionSerializer<Vec<String>> {
                &self.logs
            }

            fn get_post_owners(&self) -> &Option<Vec<Option<String>>> {
                todo!()
            }

            fn get_post_balances(&self) -> &Vec<u64> {
                todo!()
            }

            fn get_pre_balances(&self) -> &Vec<u64> {
                todo!()
            }
        }

        let program_id: &str = "Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB";

        let event_bytes = BASE64_STANDARD.decode("mFK8y42ZJnWvpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDavpYxMAAAAABIAAAAxLjI4NDI4NTg3MTMxMjk2NDg=")?;

        let txn1 = TestTxn {
            logs: OptionSerializer::Some(logs.clone()),
        };
        let events = txn1.get_program_events_from_logs(program_id);
        assert_eq!(events.len(), 1, "Should only be one event");
        assert_eq!(events[0], event_bytes, "Event bytes should match");

        // token program should not emit any events
        let no_events =
            txn1.get_program_events_from_logs("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
        assert_eq!(
            no_events.len(),
            0,
            "Token program should not emit any events"
        );

        Ok(())
    }
}
