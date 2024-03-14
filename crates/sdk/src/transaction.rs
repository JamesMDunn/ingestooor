use std::iter::Peekable;

use anyhow::{anyhow, Result};
use chrono::NaiveDateTime;
use slab_tree::{NodeMut, Tree, TreeBuilder};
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
