use crate::staking::fragmetric::layout::FundAccount;
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{Ok};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use step_ingestooor_sdk::{
    dooot::{Dooot, MintUnderlyingsGlobalDooot},
    trait_defs::cache::TimeSeriesCacheLike,
    trait_defs::transaction::TransactionLike,
    utils::{step_utils::StepUtils},
};
use std::mem::{size_of, MaybeUninit};
use std::ptr::copy_nonoverlapping;

pub struct FragmetricRestake;

pub const FRAGMETRIC_PROGRAM_ID: &str = "fragnAis7Bp6FTsMoa6YcH8UffhEw43Ph79qAiK3iF3";
// pub const USER_FUND_ACC_DISC: &[u8] = &[0xd0, 0xa6, 0x2f, 0xf1, 0xb3, 0x4c, 0x9d, 0xd4];
// pub const USER_REWARD_ACCOUNT_DISC: &[u8] = &[0x37, 0xf5, 0x7a, 0xee, 0x93, 0x59, 0xa4, 0xc6];
pub const FUND_ACCOUNT_DISC: &[u8] = &[0x31, 0x68, 0xa8, 0xd6, 0x86, 0xb4, 0xad, 0x9a];
// pub const REWARD_ACCOUNT_DISC: &[u8] = &[0xe1, 0x51, 0x1f, 0xfd, 0x54, 0xea, 0xab, 0x81];
const DISC_LEN: usize = 8;

#[async_trait]
impl TransactionParserTrait for FragmetricRestake {
    fn get_name(&self) -> &'static str {
        "Fragmetric Restaking"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::AccountId(
            FRAGMETRIC_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        let accounts = txn
            .iter_accounts()
            .filter(|a| a.owner_program == Some(FRAGMETRIC_PROGRAM_ID) && a.datum_changed);

        for acct in accounts {
            println!("acct: {:?}", acct.pubkey);
            let data = match acct.unpack_post_datum()? {
                Some(d) => d,
                None => {
                    log::warn!(
                        "Fragmetric: Missing post datum (could be closed) for account {}",
                        acct.pubkey
                    );
                    continue;
                }
            };
            let disc = &data[..DISC_LEN];
            let mut buf = &data[DISC_LEN..];
            
            assert_eq!(buf.len(), size_of::<FundAccount>());

            let mut boxed_uninit: Box<MaybeUninit<FundAccount>> = Box::new_uninit();

            if disc == FUND_ACCOUNT_DISC {
               unsafe {
                   let dst_ptr = boxed_uninit.as_mut_ptr() as *mut u8;
                   copy_nonoverlapping(buf.as_ptr(), dst_ptr, buf.len());
                   
                   let fund_acc: Box<FundAccount> = boxed_uninit.assume_init();
                    // println!("{:#?}", fund_acc);
               
                    let underlying_dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                        time: txn.get_block_time(),
                        mint_pubkey: fund_acc.receipt_token_mint.to_string(),
                        platform_program_pubkey: FRAGMETRIC_PROGRAM_ID.to_string(),
                        mints: vec![fund_acc.normalized_token.mint.to_string()],
                        mints_qty_per_one_parent: vec![(fund_acc.one_receipt_token_as_sol as f64) * 10_f64.powi(9)],
                        total_underlying_amounts: vec![fund_acc.receipt_token_supply_amount.into()],
                        discriminant_id: acct.pubkey.to_string(),
                    });
                    // println!("{:#?}", &underlying_dooot);

                    dooot.push(underlying_dooot);

                    let wrapped_underlying_dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                        time: txn.get_block_time(),
                        mint_pubkey: fund_acc.wrapped_token.mint.to_string(),
                        platform_program_pubkey: FRAGMETRIC_PROGRAM_ID.to_string(),
                        mints: vec![fund_acc.receipt_token_mint.to_string()],
                        mints_qty_per_one_parent: vec![(fund_acc.wrapped_token.retained_amount as f64) * 10_f64.powi(9)], //todo: fix
                        total_underlying_amounts: vec![fund_acc.wrapped_token.supply.into()],
                        discriminant_id: acct.pubkey.to_string(),
                    });
                    // println!("{:#?}", &wrapped_underlying_dooot);

                    dooot.push(wrapped_underlying_dooot);
                }
        }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;

    use super::*;
    use std::fs;
    use std::thread;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke() {
        // Create a runtime to be used by the spawned thread
        // let rt = tokio::runtime::Runtime::new().unwrap();
        //
        // // Spawn a thread with a larger stack size (32MB)
        // let handle = thread::Builder::new()
        //     .stack_size(32 * 1024 * 1024) // 32MB stack
        //     .spawn(move || {
        //         rt.block_on(async {
                    // let f_str = fs::read_to_string("./tests/fragmetric/fragmetric.json").unwrap();
                    let f_str = fs::read_to_string("./tests/fragmetric/frag_wrap_tx.json").unwrap();
                    // let f_str = fs::read_to_string("./tests/fragmetric/fragmetric.json").unwrap();
                    let f_json: DecodedTransaction =
                        DecodedTransaction::from_rabbit_message_json(serde_json::from_str(&f_str).unwrap())
                            .unwrap();
                    let (step_utils, cache) = init_test_extras_bare().await;
                    let mut dooot = vec![];
                    let parser: FragmetricRestake = FragmetricRestake;
                    parser
                        .invoke(&f_json, &mut dooot, &cache, &step_utils)
                        .await
                        .unwrap();
                    println!("{:#?}", dooot);
                    assert_eq!(dooot.len(), 2);
                    
        //             // Return the dooot for verification if needed
        //             dooot
        //         })
        //     })
        //     .unwrap();
        //
        // // Wait for the thread to complete
        // let _result = handle.join().unwrap();
    }
}
