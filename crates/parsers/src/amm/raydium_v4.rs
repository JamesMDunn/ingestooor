use std::collections::HashSet;

use anyhow::Result;
use async_trait::async_trait;
use borsh::BorshDeserialize;

use log::{debug, error, trace};
use rust_decimal::Decimal;
use slab_tree::NodeRef;
use solana_sdk::pubkey::Pubkey;
use solana_transaction_status::{UiInstruction, UiParsedInstruction};
use step_ingestooor_sdk::{
    cache::CacheInstance,
    rpc::RpcInstance,
    schema::{MintUnderlyingSchema, Schema, SwapSchema},
    transaction::TransactionLike,
};

#[derive(BorshDeserialize, Debug)]
struct RaydiumAmmPoolV4 {
    pub status: u64,
    pub _nonce: u64,
    pub _order_num: u64,
    pub _depth: u64,
    pub _coin_decimals: u64,
    pub _pc_decimals: u64,
    pub _state: u64,
    pub _reset_flag: u64,
    pub _min_size: u64,
    pub _vol_max_cut_ratio: u64,
    pub _amount_wave_ratio: u64,
    pub _coin_lot_size: u64,
    pub _pc_lot_size: u64,
    pub _min_price_multiplier: u64,
    pub _max_price_multiplier: u64,
    pub _system_decimals_value: u64,
    // Fees
    pub _min_separate_numerator: u64,
    pub _min_separate_denominator: u64,
    pub _trade_fee_numerator: u64,
    pub _trade_fee_denominator: u64,
    pub _pnl_numerator: u64,
    pub _pnl_denominator: u64,
    pub _swap_fee_numerator: u64,
    pub _swap_fee_denominator: u64,
    // OutPutData
    pub need_take_pnl_coin: u64,
    pub need_take_pnl_pc: u64,
    pub _total_pnl_pc: u64,
    pub _total_pnl_coin: u64,
    pub _pool_total_deposit_pc: u128,
    pub _pool_total_deposit_coin: u128,
    pub _swap_coin_in_amount: u128,
    pub _swap_pc_out_amount: u128,
    pub _swap_coin2_pc_fee: u64,
    pub _swap_pc_in_amount: u128,
    pub _swap_coin_out_amount: u128,
    pub _swap_pc2_coin_fee: u64,
    // Accounts
    pub pool_coin_token_account: Pubkey,
    pub pool_pc_token_account: Pubkey,
    pub coin_mint_address: Pubkey,
    pub pc_mint_address: Pubkey,
    pub lp_mint_address: Pubkey,
    pub amm_open_orders: Pubkey,
    pub serum_market: Pubkey,
    pub _serum_program_id: Pubkey,
    pub _amm_target_orders: Pubkey,
    pub _pool_withdraw_queue: Pubkey,
    pub _pool_temp_lp_token_account: Pubkey,
    pub _amm_owner: Pubkey,
    pub lp_reserve: u64,
    pub _padding: [u64; 3],
}
enum LiquidityPoolStatus {
    Uninitialized,
    _Initialized,
    Disabled,
    _RemoveLiquidityOnly,
    _LiquidityOnly,
    _OrderBook,
    _Swap,
    _WaitingForStart,
}
pub struct RaydiumAmmV4;

const RAYDIUM_AMM_V4_PROGRAM: &str = "675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8";

#[async_trait]
impl crate::TransactionParserTrait for RaydiumAmmV4 {
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::AccountId(
            RAYDIUM_AMM_V4_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        cache: CacheInstance,
        connection: RpcInstance,
    ) -> Result<()> {
        let accts = decoded_transaction.get_account_keys();
        let ixs = decoded_transaction.get_ix_tree()?;

        debug!(
            "Raydium AMM V4 reviewing {} ixs in {}",
            ixs.root().iter().len(),
            decoded_transaction.get_signature()
        );

        // let test = decoded_transaction.get_ix_tree()?;
        // trace!("Raydium AMM V4 ix tree: {:#?}", test);

        //the pubkeys of affected pools
        let mut pool_pubkeys = HashSet::new();
        //the raydium ixs, and their parent program id
        let mut ray_ixs = vec![];

        //iterate the ixs and build our 2 lists
        let root = ixs.root().unwrap();
        for a in root.traverse_level_order().skip(1) {
            match a.data().unwrap() {
                UiInstruction::Parsed(UiParsedInstruction::Parsed(parsed)) => {
                    //raydium ixs aren't parsed
                    if parsed.program_id == RAYDIUM_AMM_V4_PROGRAM {
                        return Err(anyhow::anyhow!(
                            "Raydium AMM V4 instruction was fully parsed?!"
                        ));
                    }
                }
                UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(partial_dec)) => {
                    if partial_dec.program_id == RAYDIUM_AMM_V4_PROGRAM {
                        //pool accounts are the 2nd account in any ray v4 instruction
                        pool_pubkeys.insert(&partial_dec.accounts[1]);
                        //add the ix and its parent program id
                        ray_ixs.push(a);
                    }
                }
                UiInstruction::Compiled(comp) => {
                    if accts[comp.program_id_index as usize].pubkey == RAYDIUM_AMM_V4_PROGRAM {
                        return Err(anyhow::anyhow!("Raydium AMM V4 instruction was compiled?!"));
                    }
                }
            }
        }

        //create the underlyings for each pool
        for pool_pubkey in pool_pubkeys {
            let pool = decoded_transaction
                .get_account_data_after(pool_pubkey.as_str())?
                .map(|data| RaydiumAmmPoolV4::try_from_slice(&data));
            match pool {
                None => {
                    error!("Failed to find Raydium AMM V4 pool data for {pool_pubkey}");
                }
                Some(Err(e)) => {
                    error!("Failed to decode Raydium AMM V4 pool data for {pool_pubkey}: {e}");
                }
                Some(Ok(pool)) => {
                    //get the underlying info
                    let u = get_underlying_info(
                        pool_pubkey,
                        &pool,
                        cache.clone(),
                        connection.clone(),
                        decoded_transaction,
                    )
                    .await;
                    if let Ok(Some(u)) = u {
                        schema.push(Schema::MintUnderlyings(u));
                    } else if let Err(e) = u {
                        error!("Failed to get underlying info for Raydium AMM V4 pool {pool_pubkey}: {e}");
                    }
                }
            }
        }

        //create the token swap for any swap ixs
        for node in ray_ixs {
            let swap = get_token_swap(decoded_transaction, &node);
            if let Ok(Some(swap)) = swap {
                schema.push(Schema::Swap(swap));
            } else if let Err(e) = swap {
                error!("Failed to get token swap for Raydium AMM V4 instruction: {e}");
            }
        }

        Ok(())
    }
}

fn get_token_swap(
    decoded_transaction: &impl TransactionLike,
    node: &NodeRef<Option<&UiInstruction>>,
) -> Result<Option<SwapSchema>> {
    let ix = match node.data().unwrap() {
        UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(a)) => a,
        _ => {
            return Err(anyhow::anyhow!(
                "Raydium AMM V4 swap instruction was not partially decoded"
            ))
        }
    };

    trace!("Raydium AMM V4 swap decoding {}", ix.data);

    let ix_bytes = bs58::decode(&ix.data).into_vec()?;
    trace!(
        "Raydium AMM V4 swap instruction has discriminator: {}",
        ix_bytes[0],
    );
    let swap = match ix_bytes[0] {
        9 | 11 => {
            //these are the 2 discriminators for swapping
            let accts = decoded_transaction.get_account_keys();
            //get the child ixs (same index, not raydium)
            //these will be the token account transfers
            let child_ixs: Vec<_> = node.children().map(|a| a.data().unwrap()).collect();
            debug!(
                "Raydium AMM V4 swap instruction  in {} has {} child ixs",
                decoded_transaction.get_signature(),
                child_ixs.len()
            );
            if child_ixs.len() != 2 {
                return Err(anyhow::anyhow!(
                    "Raydium AMM V4 swap instruction has invalid number of child ixs: {}",
                    child_ixs.len()
                ));
            }
            let out_xfer = match child_ixs[0] {
                UiInstruction::Parsed(UiParsedInstruction::Parsed(a)) => Some(a),
                _ => None,
            }
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child out ix"))?
            .parsed
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child object out ix"))?
            .get("info")
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child out ix info"))?
            .as_object()
            .ok_or_else(|| {
                anyhow::anyhow!("Raydium Failed to get parsed child out ix info as obj")
            })?;
            trace!(
                "Raydium AMM V4 swap instruction has out xfer: {:#?}",
                out_xfer
            );
            let in_xfer = match child_ixs[1] {
                UiInstruction::Parsed(UiParsedInstruction::Parsed(a)) => Some(a),
                _ => None,
            }
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child in ix"))?
            .parsed
            .as_object()
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child object in ix"))?
            .get("info")
            .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child in ix info"))?
            .as_object()
            .ok_or_else(|| {
                anyhow::anyhow!("Raydium Failed to get parsed child in ix info as obj")
            })?;
            trace!(
                "Raydium AMM V4 swap instruction has in xfer: {:#?}",
                in_xfer
            );
            let out_amt: u64 = out_xfer
                .get("amount")
                .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child out ix amount"))?
                .as_str()
                .ok_or_else(|| {
                    anyhow::anyhow!("Raydium Failed to get parsed child out ix amount as str")
                })?
                .parse()
                .map_err(|_| {
                    anyhow::anyhow!("Raydium Failed to parse parsed child out ix amount")
                })?;
            trace!(
                "Raydium AMM V4 swap instruction has out amount: {:#?}",
                out_amt
            );
            let in_amt: u64 = in_xfer
                .get("amount")
                .ok_or_else(|| anyhow::anyhow!("Raydium Failed to get parsed child in ix amount"))?
                .as_str()
                .ok_or_else(|| {
                    anyhow::anyhow!("Raydium Failed to get parsed child in ix amount as str")
                })?
                .parse()
                .map_err(|_| {
                    anyhow::anyhow!("Raydium Failed to parse parsed child in ix amount")
                })?;
            trace!(
                "Raydium AMM V4 swap instruction has in amount: {:#?}",
                in_amt
            );
            let parent = node
                .parent()
                .and_then(|a| {
                    a.data().map(|a| match a {
                        UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(a)) => {
                            Some(a.program_id.clone())
                        }
                        _ => None,
                    })
                })
                .flatten();
            let swap = SwapSchema {
                time: decoded_transaction.get_blocktime_as_naive_datetime()?,
                program_pubkey: RAYDIUM_AMM_V4_PROGRAM.to_string(),
                swap_auth_pubkey: accts[0].pubkey.clone(),
                in_mint_pubkey: "todo".to_string(),
                out_mint_pubkey: "todo".to_string(),
                in_amount: Decimal::from(in_amt),
                out_amount: Decimal::from(out_amt),
                parent_amm_program_pubkey: parent,
                platform_referral_fee: None,
                referring_platform_account_pubkey: None,
            };
            Some(swap)
        }
        _ => None,
    };
    trace!(
        "Raydium AMM V4 tx {} has swap schema: {:#?}",
        decoded_transaction.get_signature(),
        swap,
    );
    Ok(swap)
}

async fn get_underlying_info(
    pool_pubkey: &String,
    pool: &RaydiumAmmPoolV4,
    _cache: CacheInstance,
    _connection: RpcInstance,
    decoded_transaction: &impl TransactionLike,
) -> Result<Option<MintUnderlyingSchema>> {
    //some invalid state checks
    if pool.status == LiquidityPoolStatus::Disabled as u64 {
        return Ok(None);
    };
    if pool.status == LiquidityPoolStatus::Uninitialized as u64 {
        return Ok(None);
    };
    if pool.lp_mint_address == Pubkey::default() {
        return Ok(None);
    };
    if pool.pc_mint_address == pool.serum_market {
        return Ok(None);
    };

    //get the amount of token in the pool
    let pool_base_token_total = match decoded_transaction
        .get_post_token_account_balance(pool.pool_coin_token_account.to_string().as_str())
    {
        Ok(Some(b)) => b,
        Ok(None) => {
            error!(
                "Failed to find pool coin token account {} for Raydium AMM V4 pool {}",
                pool.pool_coin_token_account, pool_pubkey,
            );
            return Ok(None);
        }
        Err(e) => {
            error!(
                "Failed to get pool coin token account {} balance for Raydium AMM V4 pool {}: {e}",
                pool.pool_coin_token_account, pool_pubkey,
            );
            return Ok(None);
        }
    };
    let pool_quote_token_total = match decoded_transaction
        .get_post_token_account_balance(pool.pool_pc_token_account.to_string().as_str())
    {
        Ok(Some(b)) => b,
        Ok(None) => {
            error!(
                "Failed to find pool pc token account {} for Raydium AMM V4 pool {}",
                pool.pool_pc_token_account, pool_pubkey,
            );
            return Ok(None);
        }
        Err(e) => {
            error!(
                "Failed to get pool pc token account {} balance for Raydium AMM V4 pool {}: {e}",
                pool.pool_pc_token_account, pool_pubkey,
            );
            return Ok(None);
        }
    };
    debug!(
        "Raydium AMM V4 pool {} has base token total of {} and quote token total of {}",
        pool_pubkey, pool_base_token_total, pool_quote_token_total
    );

    //get the amount of token in open orders
    let open_orders_bytes =
        decoded_transaction.get_account_data_after(pool.amm_open_orders.to_string().as_str());
    if open_orders_bytes.is_err() {
        error!(
            "Failed to decode open orders account {} for Raydium AMM V4 pool {}",
            pool.amm_open_orders, pool_pubkey,
        );
        return Ok(None);
    }
    let open_orders_bytes = open_orders_bytes.unwrap();
    if open_orders_bytes.is_none() {
        error!(
            "Failed to find open orders account {} for Raydium AMM V4 pool {}",
            pool.amm_open_orders, pool_pubkey,
        );
        return Ok(None);
    }
    let open_orders_bytes = open_orders_bytes.unwrap();

    //in code this appears to just be the text "serum", but also in code
    //raydium sets it to 6 from what I could see.  but makes no sense like that.
    let header_byte_count = 5;

    //instead of deser an entire struct, just grab the fields we care about directly
    let oo_base_token_total = u64::from_le_bytes(
        open_orders_bytes[header_byte_count + 80..header_byte_count + 88]
            .try_into()
            .unwrap(),
    );
    let oo_quote_token_total = u64::from_le_bytes(
        open_orders_bytes[header_byte_count + 96..header_byte_count + 104]
            .try_into()
            .unwrap(),
    );
    debug!(
        "Raydium AMM V4 pool {} has oo base token total of {} and oo quote token total of {}",
        pool_pubkey, oo_base_token_total, oo_quote_token_total
    );

    let mut quote_token_total = pool_quote_token_total + oo_quote_token_total;
    let mut base_token_total = pool_base_token_total + oo_base_token_total;
    if quote_token_total == 0 || base_token_total == 0 {
        debug!(
            "Raydium AMM V4 pool {} has 0 base or quote token total",
            pool_pubkey
        );
        return Ok(None);
    }

    //subtract out the pnl
    base_token_total -= pool.need_take_pnl_coin;
    quote_token_total -= pool.need_take_pnl_pc;
    debug!(
        "Raydium AMM V4 pool {} has base token total of {} and quote token total of {} after pnl",
        pool_pubkey, base_token_total, quote_token_total
    );

    let lp_supply = pool.lp_reserve;

    debug!(
        "Raydium AMM V4 pool {} has LP token supply of {}",
        pool_pubkey, lp_supply
    );

    let mints = vec![
        pool.coin_mint_address.to_string(),
        pool.pc_mint_address.to_string(),
    ];
    let mints_qty_per_one_parent = vec![
        base_token_total as f64 / lp_supply as f64,
        quote_token_total as f64 / lp_supply as f64,
    ];
    let total_underlying_amounts = vec![
        Decimal::from(base_token_total),
        Decimal::from(quote_token_total),
    ];

    let schema = MintUnderlyingSchema {
        time: decoded_transaction.get_blocktime_as_naive_datetime()?,
        mint_pubkey: pool.lp_mint_address.to_string(),
        platform_program_pubkey: RAYDIUM_AMM_V4_PROGRAM.to_string(),
        mints,
        mints_qty_per_one_parent,
        total_underlying_amounts,
    };
    trace!(
        "Raydium AMM V4 pool {} has underlying schema: {:#?}",
        pool_pubkey,
        schema
    );
    Ok(Some(schema))
}
