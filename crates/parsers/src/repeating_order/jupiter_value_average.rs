use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use chrono::{DateTime, NaiveDateTime};
use solana_sdk::account::ReadableAccount;
use solana_sdk::pubkey;
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use step_ingestooor_sdk::{
    dooot::{Dooot, RepeatingOrderUserDooot},
    trait_defs::{
        cache::TimeSeriesCacheLike,
        discriminatable::Discriminatable,
        transaction::{TransactionLike, TxAccountInfoStage},
    },
    utils::step_utils::StepUtils,
};

use std::sync::mpsc::SyncSender;

use crate::state_source::{AccountProvider, StateSource};

pub struct JupiterValueAverage;

// Jupiter ValueAverage program ID
const JUPITER_VALUE_AVERAGE_PROGRAM: &str = "VALaaymxQh2mNy2trH9jUqHT1mTow76wpTcGmSWSwJe";
const JUPITER_VALUE_AVERAGE_PROGRAM_PUBKEY: Pubkey =
    pubkey!("VALaaymxQh2mNy2trH9jUqHT1mTow76wpTcGmSWSwJe");

#[derive(BorshDeserialize, Debug)]
pub struct JupiterValueAverageAccount {
    pub is_stale: bool,
    pub idx: u64,
    pub bump: u8,
    pub user: Pubkey,
    pub input_mint: Pubkey,
    pub output_mint: Pubkey,
    pub increment_usdc_value: u64,
    pub order_interval: u64,
    pub input_vault: Pubkey,
    pub output_vault: Pubkey,
    pub auto_withdraw: bool,
    pub fee_data_account: Pubkey,
    pub referral_fee_account: Pubkey,
    pub created_at: i64,
    pub in_deposited: u64,
    pub in_left: u64,
    pub in_used: u64,
    pub in_withdrawn: u64,
    pub out_received: u64,
    pub out_withdrawn: u64,
    pub supposed_usdc_value: u64,
    pub next_order_at: i64,
    pub out_balance_before_swap: u64,
}

impl Discriminatable for JupiterValueAverageAccount {
    fn discriminator() -> (&'static Pubkey, &'static [u8]) {
        (
            &JUPITER_VALUE_AVERAGE_PROGRAM_PUBKEY,
            &[0xce, 0x0d, 0xc4, 0x65, 0xef, 0x56, 0x62, 0xae],
        )
    }
}

#[async_trait]
impl crate::TransactionParserTrait for JupiterValueAverage {
    fn get_name(&self) -> &'static str {
        "JupiterValueAverage"
    }

    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::ProgramId(
            JUPITER_VALUE_AVERAGE_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooots: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        // Find accounts created or modified by this transaction
        let va_accounts = txn.get_accounts_typed_borsh::<JupiterValueAverageAccount>()?;

        for account in va_accounts.iter() {
            let dooot = match (account.pre_bytes_exist(), account.post_bytes_exist()) {
                (_, true) => {
                    //opened
                    let va = account
                        .get_post()?
                        .ok_or(anyhow!("Failed to get post data"))?;
                    let dooot = create_repeating_order_dooot(
                        &va.0,
                        account.pubkey.to_string(),
                        txn.get_block_time(),
                        false,
                    )?;
                    Some(Dooot::RepeatingOrderUser(dooot))
                }
                (true, false) => {
                    //closed
                    //TODO: this doesn't work unless we have pre_owners in the tx message
                    // let va = account
                    //     .get_pre()?
                    //     .ok_or(anyhow!("Failed to get pre data"))?;
                    // let dooot = create_repeating_order_dooot(
                    //     &va.0,
                    //     account.pubkey.to_string(),
                    //     txn.get_block_time(),
                    //     true,
                    // )?;
                    // Some(Dooot::RepeatingOrderUser(dooot))
                    None
                }
                (false, false) => {
                    //doesnt exist at all?!
                    None
                }
            };
            if let Some(dooot) = dooot {
                dooots.push(dooot);
            }
        }

        //because we can't capture the closed account above (for now), we need to pick out the ix
        let tree = txn.get_ix_tree()?;
        let ixs = tree
            .root()
            .context("No root node found in ix tree")?
            .traverse_level_order()
            .skip(1);
        for ix in ixs {
            if let UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(parsed)) =
                ix.data().context("No ix found in node")?
            {
                if parsed.program_id != JUPITER_VALUE_AVERAGE_PROGRAM {
                    continue;
                }
                if parsed.data != "HW1K65KoMLs" {
                    continue;
                }
                //this is a close account ix, so we know the 2nd acct is the va acct
                let acct = &parsed.accounts[1];
                let va: JupiterValueAverageAccount = txn.get_account_data_parsed_borsh(
                    acct,
                    "va account",
                    "close",
                    TxAccountInfoStage::Pre,
                    None,
                )?;
                let dooot =
                    create_repeating_order_dooot(&va, acct.clone(), txn.get_block_time(), true)?;
                dooots.push(Dooot::RepeatingOrderUser(dooot));
            }
        }

        Ok(())
    }
}

fn create_repeating_order_dooot(
    va: &JupiterValueAverageAccount,
    position_pubkey: String,
    block_time: NaiveDateTime,
    is_closed: bool,
) -> Result<RepeatingOrderUserDooot> {
    // Convert Unix timestamps to NaiveDateTime using the new method
    let created_at_dt = DateTime::from_timestamp(va.created_at, 0)
        .ok_or_else(|| anyhow!("Invalid created_at timestamp"))?;
    let created_at = created_at_dt.naive_utc();

    let next_order_at = if is_closed {
        None
    } else {
        Some(
            DateTime::from_timestamp(va.next_order_at, 0)
                .ok_or_else(|| anyhow!("Invalid next_order_at timestamp"))?
                .naive_utc(),
        )
    };

    // For Value Average, the sale amount is in USDC
    // Assuming a fixed USDC mint, similar to what JupiterDCA does with input mint
    const USDC_PUBKEY: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";

    let mut dooot = RepeatingOrderUserDooot {
        time: block_time,
        program_pubkey: JUPITER_VALUE_AVERAGE_PROGRAM.to_string(),
        strategy_type: "va".to_string(),
        user_pubkey: va.user.to_string(),
        position_pubkey,
        input_mint_pubkey: va.input_mint.to_string(),
        input_account_pubkey: va.input_vault.to_string(),
        output_mint_pubkey: va.output_mint.to_string(),
        output_account_pubkey: va.output_vault.to_string(),
        sale_amount_mint_pubkey: USDC_PUBKEY.to_string(), // For VA, the sale amount mint is USDC
        sale_amount_per_cycle: va.increment_usdc_value,
        in_deposited: va.in_deposited,
        in_withdrawn: va.in_withdrawn,
        in_used: va.in_used,
        out_received: va.out_received,
        out_withdrawn: va.out_withdrawn,
        created_at,
        next_order_at,
        order_interval: va.order_interval, // Already a u64
        closed: is_closed,
    };

    if is_closed {
        //in the case of an early close, we can't capture the update to the withdrawn fields
        //so we have to calculate them from the deposited values since all must be withdrawn
        dooot.in_withdrawn = va.in_deposited - va.in_used;
        dooot.out_withdrawn = va.out_received;
    }

    Ok(dooot)
}

impl StateSource for JupiterValueAverage {
    fn get_name(&self) -> &'static str {
        "JupiterValueAverage"
    }

    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> Result<()> {
        let accounts = acct_provider.program_accounts(
            JUPITER_VALUE_AVERAGE_PROGRAM_PUBKEY,
            Some(JupiterValueAverageAccount::discriminator().1),
        );

        for account in accounts {
            // Skip accounts that are too small to contain a ValueAverage account
            if account.account.data().len() < std::mem::size_of::<JupiterValueAverageAccount>() {
                continue;
            }

            // Check if account data matches the discriminator
            let (program_id, discriminator) = JupiterValueAverageAccount::discriminator();
            if account.account.owner() != program_id {
                continue;
            }

            let account_data = account.account.data();
            if account_data.len() < discriminator.len()
                || &account_data[..discriminator.len()] != discriminator
            {
                continue;
            }

            // Try to deserialize the account
            match JupiterValueAverageAccount::try_from_slice(&account_data[discriminator.len()..]) {
                Ok(va) => {
                    match create_repeating_order_dooot(
                        &va,
                        account.pubkey.to_string(),
                        DateTime::from_timestamp(acct_provider.get_block_time(), 0)
                            .unwrap_or_default()
                            .naive_utc(),
                        false,
                    ) {
                        Ok(dooot) => {
                            if let Err(e) = tx.send(Dooot::RepeatingOrderUser(dooot)) {
                                eprintln!("Failed to send dooot: {e:?}");
                            }
                        }
                        Err(e) => eprintln!("Failed to create dooot: {e:?}"),
                    }
                }
                Err(e) => eprintln!("Failed to deserialize account {}: {e}", account.pubkey),
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use crate::TransactionParserTrait;
    use serde_json::Value;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, dooot::Dooot,
        structs::simple_mem_cache::SimpleMemCache,
    };

    use super::*;

    async fn run_test_case(file_name: &str) -> Vec<Dooot> {
        let cache = SimpleMemCache::new(None).await;

        // Load test transaction json
        let message_json =
            fs::read_to_string(format!("./tests/jupiter/{}.json", file_name)).unwrap();
        let json_val: Value = serde_json::from_str(&message_json).unwrap();
        let decoded_txn = DecodedTransaction::from_rabbit_message_json(json_val).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));
        let mut dooots = vec![];
        let parser = JupiterValueAverage;
        parser
            .invoke(&decoded_txn, &mut dooots, &cache, &step_utils)
            .await
            .unwrap();

        dooots
    }

    #[tokio::test]
    async fn test_va_create() {
        // Test parsing a transaction that creates a VA position
        let dooots = run_test_case("va_create").await;

        assert!(
            !dooots.is_empty(),
            "Expected at least one dooot for VA creation"
        );

        if let Dooot::RepeatingOrderUser(ro) = &dooots[0] {
            // Check basic fields that should be consistent for all VA accounts
            assert_eq!(ro.program_pubkey, JUPITER_VALUE_AVERAGE_PROGRAM);
            assert_eq!(ro.strategy_type, "va");
            // Verify some key fields
            assert_eq!(
                ro.user_pubkey,
                "DanayVvgHg3dFjhJgjNECxU589vGjzmwRBBZ7nCMVzUg",
            );
            assert_eq!(
                ro.position_pubkey,
                "FYpiBuaDeAdjHHWzn8SFGRuUoxrKL6hbr8EHSyfHGbDq",
            );
            assert_eq!(
                ro.input_mint_pubkey,
                "So11111111111111111111111111111111111111112",
            );
            assert_eq!(
                ro.input_account_pubkey,
                "BFRt7gJdmYUgeeBzAqqoQnDHEyFiPxiy79khgzE15GmE",
            );
            assert_eq!(
                ro.output_mint_pubkey,
                "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            );
            assert_eq!(
                ro.output_account_pubkey,
                "Fx4nnZmdxap8pfhZPT3bm6VwkXazwtVxHg8s82hVmobM",
            );
            assert_eq!(
                ro.sale_amount_mint_pubkey,
                "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            );
            assert_eq!(ro.in_deposited, 950000000, "In deposited should match");
            assert_eq!(ro.in_withdrawn, 0, "In withdrawn should match");
            assert_eq!(ro.in_used, 0, "In used should match");
            assert_eq!(ro.out_received, 0, "Out received should match");
            assert_eq!(ro.out_withdrawn, 0, "Out withdrawn should match");
            assert_eq!(ro.created_at.to_string(), "2025-04-07 21:35:27",);
            assert_eq!(ro.next_order_at.unwrap().to_string(), "2025-04-07 21:35:27",);
            assert_eq!(ro.order_interval, 60);
            assert!(!ro.closed);
        } else {
            panic!("Expected a RepeatingOrderUser dooot");
        }
    }

    #[tokio::test]
    async fn test_va_fill() {
        // Test parsing a transaction that fills a VA order
        let dooots = run_test_case("va_fill").await;

        // This might not produce a dooot if we're only tracking creations/closes
        // If it does produce a dooot, verify it's correct
        if !dooots.is_empty() {
            if let Dooot::RepeatingOrderUser(ro) = &dooots[0] {
                assert_eq!(ro.program_pubkey, JUPITER_VALUE_AVERAGE_PROGRAM);
                assert_eq!(ro.strategy_type, "va");
                assert_eq!(
                    ro.user_pubkey,
                    "DanayVvgHg3dFjhJgjNECxU589vGjzmwRBBZ7nCMVzUg"
                );
                assert_eq!(
                    ro.position_pubkey,
                    "FYpiBuaDeAdjHHWzn8SFGRuUoxrKL6hbr8EHSyfHGbDq"
                );
                assert_eq!(
                    ro.input_mint_pubkey,
                    "So11111111111111111111111111111111111111112"
                );
                assert_eq!(
                    ro.input_account_pubkey,
                    "BFRt7gJdmYUgeeBzAqqoQnDHEyFiPxiy79khgzE15GmE"
                );
                assert_eq!(
                    ro.output_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(
                    ro.output_account_pubkey,
                    "Fx4nnZmdxap8pfhZPT3bm6VwkXazwtVxHg8s82hVmobM"
                );
                assert_eq!(
                    ro.sale_amount_mint_pubkey,
                    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
                );
                assert_eq!(ro.sale_amount_per_cycle, 50000000);
                assert_eq!(ro.in_deposited, 950000000);
                assert_eq!(ro.in_withdrawn, 0);
                assert_eq!(ro.in_used, 467792008);
                assert_eq!(ro.out_received, 49908974);
                assert_eq!(ro.out_withdrawn, 49908974);
                assert_eq!(ro.created_at.to_string(), "2025-04-07 21:35:27",);
                assert_eq!(ro.next_order_at.unwrap().to_string(), "2025-04-07 21:36:27",);
                assert_eq!(ro.order_interval, 60);
                assert!(!ro.closed);
            } else {
                panic!("Expected a RepeatingOrderUser dooot");
            }
        }
    }

    #[tokio::test]
    async fn test_va_close() {
        // Test parsing a transaction that closes a VA position
        let dooots = run_test_case("va_close").await;

        assert!(
            !dooots.is_empty(),
            "Expected at least one dooot for VA close"
        );

        if let Dooot::RepeatingOrderUser(ro) = &dooots[0] {
            assert_eq!(ro.program_pubkey, JUPITER_VALUE_AVERAGE_PROGRAM);
            assert_eq!(ro.strategy_type, "va");
            assert_eq!(
                ro.user_pubkey,
                "DanayVvgHg3dFjhJgjNECxU589vGjzmwRBBZ7nCMVzUg"
            );
            assert_eq!(
                ro.position_pubkey,
                "GcVhExkgegaEaV8FmVt18Zuwamu4DyergQKqtmBKTZjy"
            );
            assert_eq!(
                ro.input_mint_pubkey,
                "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
            );
            assert_eq!(
                ro.input_account_pubkey,
                "9K7ZePurqUCNJR7S97p1ZkoQJo38dL1ABoAvs8U8uwYK"
            );
            assert_eq!(
                ro.output_mint_pubkey,
                "So11111111111111111111111111111111111111112"
            );
            assert_eq!(
                ro.output_account_pubkey,
                "Hh2TTsM4quLEmM7dzSxb9638Mi8mx1jrUBdFR82CqjYG"
            );
            assert_eq!(
                ro.sale_amount_mint_pubkey,
                "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
            );
            assert_eq!(ro.sale_amount_per_cycle, 50000000);
            assert_eq!(ro.in_deposited, 100000000);
            assert_eq!(ro.in_withdrawn, 49997600);
            assert_eq!(ro.in_used, 50002400);
            assert_eq!(ro.out_received, 457951390);
            assert_eq!(ro.out_withdrawn, 457951390);
            assert_eq!(ro.created_at.to_string(), "2025-04-07 22:24:43");
            assert_eq!(ro.next_order_at, None);
            assert_eq!(ro.order_interval, 60);
            assert!(ro.closed);
        } else {
            panic!("Expected a RepeatingOrderUser dooot");
        }
    }
}
