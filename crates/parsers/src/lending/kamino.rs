use anyhow::{anyhow, Result};
use bytemuck::checked::try_from_bytes;
use fixed::types::U68F60;
use rust_decimal::Decimal;
use solana_sdk::pubkey::Pubkey;

use std::{collections::HashMap, str::FromStr, sync::Arc};
use step_ingestooor_idl_gens::kamino_lend_gen::{Obligation, Reserve};

use async_trait::async_trait;
use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{
        lending::{LendingGStateSchema, LendingUStateSchema},
        Schema,
    },
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::step_utils::StepUtils,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct KaminoLend;

pub const KAMINO_LEND_PROGRAM: &str = "KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD";

#[async_trait]
impl TransactionParserTrait for KaminoLend {
    fn get_name(&self) -> &'static str {
        "KaminoLend"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            KAMINO_LEND_PROGRAM.into(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schemas: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _rpc_client: RpcInstance,
        _step_utils: &StepUtils,
    ) -> Result<()> {
        let acc_iter = txn
            .iter_accounts()
            .filter(|a| a.owner_program.is_some_and(|v| v == KAMINO_LEND_PROGRAM));

        // Make a new vec containing the unpacked data so that it lives long enough,
        // so that our zero_copy references can be stored in the below collections
        let mut accounts = vec![];
        for acc in acc_iter {
            let unpacked = acc
                .clone()
                .unpack_post_datum()?
                .ok_or_else(|| anyhow!("No post datum for KL acct!"))?;

            accounts.push((acc, unpacked))
        }

        let mut reserve_accts = HashMap::new();
        // Make GState Schemas from this
        let mut changed_reserves = vec![];
        // Make UState Schemas from this
        let mut changed_user_accts = vec![];

        for (acc, data) in accounts.iter() {
            let disc = &data[0..8];

            let key = acc.pubkey;

            if disc == Reserve::DISCRIMINATOR {
                // Deser all Reserves since we may need them
                let res: &Reserve = try_from_bytes(&data[8..])
                    .map_err(|e| anyhow!("Error deserializing KL Reserve account: {e}"))?;

                let pk = Pubkey::from_str(key)?;
                reserve_accts.insert(pk, res);

                if acc.datum_changed {
                    changed_reserves.push(pk);
                }
            } else if disc == Obligation::DISCRIMINATOR && acc.datum_changed {
                // Only deser USER accounts that changed.
                let ob: &Obligation = try_from_bytes(&data[8..])
                    .map_err(|e| anyhow!("Error deserializing KL Obligation account: {e}"))?;

                changed_user_accts.push(ob);
            }
        }

        // Go through user accounts and create schemas
        for user_acc in changed_user_accts {
            let user_pubkey = user_acc.owner.to_string();
            // User deposits
            for deposit in user_acc.deposits {
                let amt = U68F60::from(deposit.deposited_amount);
                let Some(reserve) = reserve_accts.get(&deposit.deposit_reserve) else {
                    // Not in `accounts` for this txn
                    continue;
                };
                let mint = reserve.collateral.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let deposit_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: Decimal::ZERO,
                    deposits: token_amount,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_blocktime_as_naive_datetime()?,
                });

                schemas.push(deposit_schema);
            }

            // User borrows
            for borrow in user_acc.borrows {
                let amt = Self::sf_to_fixed(borrow.borrowed_amount_sf);
                let Some(reserve) = reserve_accts.get(&borrow.borrow_reserve) else {
                    // Not in `accounts` for this txn
                    continue;
                };
                let mint = reserve.collateral.mint_pubkey.to_string();
                let token_amount = reserve.collateral_to_liquidity(amt);

                let borrow_schema = Schema::LendingUState(LendingUStateSchema {
                    borrows: token_amount,
                    deposits: Decimal::ZERO,
                    mint,
                    platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                    user_pubkey: user_pubkey.clone(),
                    time: txn.get_blocktime_as_naive_datetime()?,
                });

                schemas.push(borrow_schema);
            }
        }

        // Make global states from changed Reserves
        for res_key in changed_reserves {
            let reserve = reserve_accts
                .get(&res_key)
                .ok_or_else(|| anyhow!("Reserve not found in txn {}", txn.get_signature()))?;

            let mint = reserve.collateral.mint_pubkey.to_string();

            let (supply_apr, borrow_apr) = reserve.get_rates();
            let total_deposits =
                Decimal::from(reserve.liquidity.total_supply().floor().to_num::<u64>());
            let total_borrows =
                Decimal::from(reserve.liquidity.total_borrows().floor().to_num::<u64>());

            let g_schema = Schema::LendingGState(LendingGStateSchema {
                borrow_apr,
                supply_apr,
                mint,
                platform_program_pubkey: KAMINO_LEND_PROGRAM.into(),
                total_deposits,
                total_borrows,
                time: txn.get_blocktime_as_naive_datetime()?,
            });

            schemas.push(g_schema);
        }

        Ok(())
    }
}

impl KaminoLend {
    pub fn sf_to_fixed(num: u128) -> U68F60 {
        U68F60::from_bits(num)
    }

    pub fn liquidity_val_to_collateral(rate: U68F60, liq_amt: u64) -> u64 {
        (rate * u128::from(liq_amt)).floor().to_num()
    }

    pub fn collateral_to_liquidity(rate: U68F60, collateral_amt: U68F60) -> Decimal {
        Decimal::from((collateral_amt / rate).floor().to_num::<u64>())
    }
}
