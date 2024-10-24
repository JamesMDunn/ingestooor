use std::{collections::HashMap, str::FromStr, sync::Arc};

use anyhow::Result;
use async_trait::async_trait;
use borsh::BorshDeserialize;
use fixed::types::I80F48;
use rust_decimal::{prelude::Zero, Decimal};
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use step_ingestooor_idl_gens::marginfi_gen::{Balance, Bank, InstructionUnion, MarginfiAccount};
use step_ingestooor_sdk::{
    dooot::{lending::LendingGStateDooot, Dooot, LendingUStateDooot},
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        step_utils::StepUtils,
        util_fns::{convert_blocktime_to_micros, get_partially_decoded_variant},
    },
};
use tokio::sync::Mutex;

use crate::{state_source::StateSource, TransactionParserFilter, TransactionParserTrait};

pub const MARGINFI_PROGRAM: &str = "MFv2hWf31Z9kbCa1snEPYctwafyhdvnV7FZnsebVacA";

pub struct Marginfi;

#[async_trait]
impl TransactionParserTrait for Marginfi {
    fn get_name(&self) -> &'static str {
        "Marginfi"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            MARGINFI_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc_client: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        for ix in txn.get_flattened_ixs() {
            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };

            if part_dec.program_id != MARGINFI_PROGRAM {
                continue;
            }

            let ix_bytes_decoded = bs58::decode(&part_dec.data).into_vec()?;
            let ix_decoded = InstructionUnion::try_from_slice(&ix_bytes_decoded)?;

            let user_account_addr: &str;
            let bank_addr: &str;

            match ix_decoded {
                InstructionUnion::LendingAccountDeposit(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountBorrow(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountLiquidate(_) => {
                    user_account_addr = &part_dec.accounts[5];
                    bank_addr = &part_dec.accounts[2];
                }
                InstructionUnion::LendingAccountRepay(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                InstructionUnion::LendingAccountWithdraw(_) => {
                    user_account_addr = &part_dec.accounts[1];
                    bank_addr = &part_dec.accounts[3];
                }
                _ => continue,
            }

            let Some(lending_acct) = txn
                .get_account_data_after(user_account_addr)?
                .map(|bytes| MarginfiAccount::try_from_slice(&bytes[8..]))
                .transpose()?
            else {
                continue;
            };

            let Some(bank_acct) = txn
                .get_account_data_after(bank_addr)?
                .map(|bytes| Bank::try_from_slice(&bytes[8..]))
                .transpose()?
            else {
                continue;
            };

            // One day these will work :( ....
            // let lending_acct = bytemuck::try_from_bytes::<MarginfiAccount>(&lending_acct_data[8..])
            //     .map_err(|err| {
            //         anyhow!("Failed to deserialize lending account post datum ({err:?})")
            //     })?;

            // let bank_acct =
            //     bytemuck::try_from_bytes::<Bank>(&bank_acct_data[8..]).map_err(|err| {
            //         anyhow!("Failed to deserialize bank account post datum ({err:?})")
            //     })?;

            let (total_deposits, total_borrows) = Self::get_bank_token_totals(&bank_acct);

            let blocktime = txn.get_block_time();
            let mint = bank_acct.mint.to_string();

            let (lending_apr, borrow_apr, ..) = bank_acct.get_rates().unwrap_or_default();

            let supply_apr = lending_apr.to_num::<f64>();
            let borrow_apr = borrow_apr.to_num::<f64>();

            let market = bank_acct.group.to_string();

            let global_lending_state = Dooot::LendingGState(LendingGStateDooot {
                mint: mint.clone(),
                platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                time: blocktime,
                total_borrows,
                total_deposits,
                borrow_apr,
                supply_apr,
                supply_value_ratio: Some(bank_acct.asset_share_value.try_into()?),
                borrow_value_ratio: Some(bank_acct.liability_share_value.try_into()?),
                pool_pubkey: Some(market.clone()),
            });

            dooot.push(global_lending_state);

            let user_balance = Self::get_user_balance_for_bank(&lending_acct, bank_addr);
            let (user_deposits, user_borrows) = user_balance
                .map(|balance| Self::get_user_balance_token_amounts(balance, &bank_acct))
                // No balance found, so user must have withdrew all/repaid all, etc. Record 0s
                .unwrap_or((Decimal::zero(), Decimal::zero()));

            let borrow_shares = user_balance
                .map(|bal| bal.liability_shares.try_into())
                .transpose()?;
            let deposit_shares = user_balance
                .map(|bal| bal.asset_shares.try_into())
                .transpose()?;

            let user_lending_state = Dooot::LendingUState(LendingUStateDooot {
                borrows: user_borrows,
                deposits: user_deposits,
                time: blocktime,
                platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                mint,
                user_pubkey: lending_acct.authority.to_string(),
                pool_pubkey: Some(market.clone()),
                borrow_shares,
                deposit_shares,
            });

            dooot.push(user_lending_state);
        }

        Ok(())
    }
}

impl Marginfi {
    #[inline]
    pub fn get_bank_token_totals(bank: &Bank) -> (Decimal, Decimal) {
        let asset_share_value: I80F48 = bank.asset_share_value.into();
        let liability_share_value: I80F48 = bank.liability_share_value.into();

        let total_asset_shares: I80F48 = bank.total_asset_shares.into();
        let total_liability_shares: I80F48 = bank.total_liability_shares.into();

        let total_asset_shares_val = asset_share_value * total_asset_shares;
        let total_liability_shares_val = liability_share_value * total_liability_shares;

        let total_asset_shares_val = Self::i80f48_to_decimal(total_asset_shares_val);
        let total_liability_shares_val = Self::i80f48_to_decimal(total_liability_shares_val);

        (total_asset_shares_val, total_liability_shares_val)
    }

    #[inline]
    pub fn get_user_balance_token_amounts(
        user_balance: &Balance,
        bank: &Bank,
    ) -> (Decimal, Decimal) {
        let asset_share_value: I80F48 = bank.asset_share_value.into();
        let liability_share_value: I80F48 = bank.liability_share_value.into();

        let user_asset_shares: I80F48 = user_balance.asset_shares.into();
        let user_liability_shares: I80F48 = user_balance.liability_shares.into();

        let user_asset_shares_val = asset_share_value * user_asset_shares;
        let user_liability_shares_val = liability_share_value * user_liability_shares;

        let user_asset_shares_val = Self::i80f48_to_decimal(user_asset_shares_val);
        let user_liability_shares_val = Self::i80f48_to_decimal(user_liability_shares_val);

        (user_asset_shares_val, user_liability_shares_val)
    }

    #[inline]
    pub fn i80f48_to_decimal(value: I80F48) -> Decimal {
        // Shift out the decimal portion of the I80F*48*
        let val = value.to_bits() >> 48;
        Decimal::from(val)
    }

    #[inline]
    pub fn get_user_balance_for_bank<'a>(
        lending_acc: &'a MarginfiAccount,
        bank_pk: &str,
    ) -> Option<&'a Balance> {
        lending_acc
            .lending_account
            .balances
            .iter()
            .find(|bal| bal.bank_pk.to_string() == bank_pk)
    }
}

impl StateSource for Marginfi {
    fn get_name(&self) -> &'static str {
        "Marginfi"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl crate::state_source::AccountProvider,
        tx: std::sync::mpsc::SyncSender<Dooot>,
    ) {
        let bt = acct_provider.get_block_time();
        let blocktime = convert_blocktime_to_micros(bt, Some(0), None).unwrap();

        let bank_disc = [0x8e, 0x31, 0xa6, 0xf2, 0x32, 0x42, 0x61, 0xbc];
        let user_acct_disc = [0x43, 0xb2, 0x82, 0x6d, 0x7e, 0x72, 0x1c, 0x2a];

        let all_accts =
            acct_provider.program_accounts(Pubkey::from_str(MARGINFI_PROGRAM).unwrap(), None);
        let mut banks: HashMap<Pubkey, Bank> = HashMap::new();
        let mut user_accts_missing_banks: HashMap<Pubkey, (MarginfiAccount, Vec<Balance>)> =
            HashMap::new();

        for acct in all_accts {
            let data = acct.account.data();
            let key = acct.pubkey;
            let Some(disc_slice) = data.get(0..8) else {
                continue;
            };

            if disc_slice == bank_disc {
                // Bank acct.
                let Ok(bank) = Bank::deserialize(&mut &data[8..]) else {
                    log::warn!("Failed to deserialize Bank {key}");
                    continue;
                };

                banks.insert(key, bank);

                let (total_deposits, total_borrows) = Self::get_bank_token_totals(&bank);
                let (lending_apr, borrow_apr, ..) = bank.get_rates().unwrap_or_default();

                let supply_apr = lending_apr.to_num::<f64>();
                let borrow_apr = borrow_apr.to_num::<f64>();

                let mint = bank.mint.to_string();

                let market = bank.group.to_string();

                let global_lending_state = Dooot::LendingGState(LendingGStateDooot {
                    mint: mint.clone(),
                    platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                    time: blocktime,
                    total_borrows,
                    total_deposits,
                    borrow_apr,
                    supply_apr,
                    pool_pubkey: Some(market),
                    supply_value_ratio: Some(bank.asset_share_value.try_into().unwrap()),
                    borrow_value_ratio: Some(bank.liability_share_value.try_into().unwrap()),
                });

                tx.send(global_lending_state).unwrap();
            } else if disc_slice == user_acct_disc {
                // MarginfiAccount acct.
                let Ok(user_acct) = MarginfiAccount::deserialize(&mut &data[8..]) else {
                    log::warn!("Failed to deserialize MarginfiAccount {key}");
                    continue;
                };

                for balance in user_acct.lending_account.balances.iter() {
                    let bank_pk = balance.bank_pk;

                    let Some(bank) = banks.get(&bank_pk) else {
                        // No bank found in our map for this acct,
                        // We'll come back to these later
                        let entry = user_accts_missing_banks
                            .entry(key)
                            .or_insert((user_acct, vec![]));
                        entry.1.push(*balance);
                        continue;
                    };

                    let market = bank.group.to_string();

                    let (user_deposits, user_borrows) =
                        Self::get_user_balance_token_amounts(balance, bank);

                    let deposit_shares = balance.asset_shares.try_into().ok();
                    let borrow_shares = balance.liability_shares.try_into().ok();

                    let user_lending_state = Dooot::LendingUState(LendingUStateDooot {
                        borrows: user_borrows,
                        deposits: user_deposits,
                        time: blocktime,
                        platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                        mint: bank.mint.to_string(),
                        user_pubkey: user_acct.authority.to_string(),
                        pool_pubkey: Some(market),
                        borrow_shares,
                        deposit_shares,
                    });

                    tx.send(user_lending_state).unwrap();
                }
            }
        }

        // Circle back and try to pair every user balance with a Bank
        for (user_acct_pk, (acct, balances)) in user_accts_missing_banks {
            for balance in balances {
                let bank_pk = balance.bank_pk;

                let Some(bank) = banks.get(&bank_pk) else {
                    log::error!("Bank {bank_pk} still not found on second run of Marginfi accounts for user acct {user_acct_pk}! Snapshot may be incomplete!");
                    continue;
                };

                let market = bank.group.to_string();

                let (user_deposits, user_borrows) =
                    Self::get_user_balance_token_amounts(&balance, bank);

                let deposit_shares = balance.asset_shares.try_into().ok();
                let borrow_shares = balance.liability_shares.try_into().ok();

                let user_lending_state = Dooot::LendingUState(LendingUStateDooot {
                    borrows: user_borrows,
                    deposits: user_deposits,
                    time: blocktime,
                    platform_program_pubkey: MARGINFI_PROGRAM.to_string(),
                    mint: bank.mint.to_string(),
                    user_pubkey: acct.authority.to_string(),
                    pool_pubkey: Some(market),
                    borrow_shares,
                    deposit_shares,
                });

                tx.send(user_lending_state).unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, utils::test_utils::init_test_extras_bare,
    };

    #[tokio::test]
    async fn test_deserialization() {
        let (cache, rpc, utils) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/marginfi/deser.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Marginfi;

        parser
            .invoke(&decoded, &mut dooot, cache, rpc, &utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_deserialization_2() {
        let (cache, rpc, utils) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/marginfi/deser_2.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut dooot = vec![];
        let parser = Marginfi;

        parser
            .invoke(&decoded, &mut dooot, cache, rpc, &utils)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_deserialization_3() {
        let (cache, rpc, utils) = init_test_extras_bare().await;
        let txn_f = fs::read_to_string("tests/marginfi/deser_3.json").unwrap();
        let decoded = serde_json::from_str(&txn_f).unwrap();
        let decoded = DecodedTransaction::from_rabbit_message_json(decoded).unwrap();

        let mut schema = vec![];
        let parser = Marginfi;

        parser
            .invoke(&decoded, &mut schema, cache, rpc, &utils)
            .await
            .unwrap();
    }
}
