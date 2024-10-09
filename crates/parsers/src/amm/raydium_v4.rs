/**
 * Good doc:
 * https://github.com/raydium-io/raydium-docs/blob/master/dev-resources/raydium-hybrid-amm-dev-doc.pdf
 */
use std::{
    collections::HashSet,
    sync::{mpsc::SyncSender, Arc},
};

use anyhow::Result;
use async_trait::async_trait;

use borsh::BorshDeserialize;
use log::{debug, error, trace};
use rust_decimal::Decimal;
use slab_tree::NodeRef;
use solana_sdk::{account::ReadableAccount, pubkey::Pubkey};
use solana_transaction_status::{
    UiInstruction, UiParsedInstruction, UiPartiallyDecodedInstruction,
};
use step_ingestooor_sdk::{
    dooot::{
        CurveType, Dooot, LPInfoGStateDooot, LPInfoUnderlyingMintVault, MintUnderlyingDooot,
        SwapDooot,
    },
    rpc::RpcInstance,
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::{
        constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
        step_utils::StepUtils,
    },
};
use tokio::sync::Mutex;

use crate::state_source::{AccountProvider, StateSource};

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

// https://github.com/raydium-io/raydium-amm/blob/master/program/src/state.rs
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fees {
    /// numerator of the min_separate
    pub min_separate_numerator: u64,
    /// denominator of the min_separate
    pub min_separate_denominator: u64,

    /// numerator of the fee
    pub trade_fee_numerator: u64,
    /// denominator of the fee
    /// and 'trade_fee_denominator' must be equal to 'min_separate_denominator'
    pub trade_fee_denominator: u64,

    /// numerator of the pnl
    pub pnl_numerator: u64,
    /// denominator of the pnl
    pub pnl_denominator: u64,

    /// numerator of the swap_fee
    pub swap_fee_numerator: u64,
    /// denominator of the swap_fee
    pub swap_fee_denominator: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StateData {
    /// delay to take pnl coin
    pub need_take_pnl_coin: u64,
    /// delay to take pnl pc
    pub need_take_pnl_pc: u64,
    /// total pnl pc
    pub total_pnl_pc: u64,
    /// total pnl coin
    pub total_pnl_coin: u64,
    /// ido pool open time
    pub pool_open_time: u64,
    /// padding for future updates
    pub padding: [u64; 2],
    /// switch from orderbookonly to init
    pub orderbook_to_init_time: u64,

    /// swap coin in amount
    pub swap_coin_in_amount: u128,
    /// swap pc out amount
    pub swap_pc_out_amount: u128,
    /// charge pc as swap fee while swap pc to coin
    pub swap_acc_pc_fee: u64,

    /// swap pc in amount
    pub swap_pc_in_amount: u128,
    /// swap coin out amount
    pub swap_coin_out_amount: u128,
    /// charge coin as swap fee while swap coin to pc
    pub swap_acc_coin_fee: u64,
}

#[cfg_attr(feature = "client", derive(Debug))]
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct AmmInfo {
    /// Initialized status.
    pub status: u64,
    /// Nonce used in program address.
    /// The program address is created deterministically with the nonce,
    /// amm program id, and amm account pubkey.  This program address has
    /// authority over the amm's token coin account, token pc account, and pool
    /// token mint.
    pub nonce: u64,
    /// max order count
    pub order_num: u64,
    /// within this range, 5 => 5% range
    pub depth: u64,
    /// coin decimal
    pub coin_decimals: u64,
    /// pc decimal
    pub pc_decimals: u64,
    /// amm machine state
    pub state: u64,
    /// amm reset_flag
    pub reset_flag: u64,
    /// min size 1->0.000001
    pub min_size: u64,
    /// vol_max_cut_ratio numerator, sys_decimal_value as denominator
    pub vol_max_cut_ratio: u64,
    /// amount wave numerator, sys_decimal_value as denominator
    pub amount_wave: u64,
    /// coinLotSize 1 -> 0.000001
    pub coin_lot_size: u64,
    /// pcLotSize 1 -> 0.000001
    pub pc_lot_size: u64,
    /// min_cur_price: (2 * amm.order_num * amm.pc_lot_size) * max_price_multiplier
    pub min_price_multiplier: u64,
    /// max_cur_price: (2 * amm.order_num * amm.pc_lot_size) * max_price_multiplier
    pub max_price_multiplier: u64,
    /// system decimal value, used to normalize the value of coin and pc amount
    pub sys_decimal_value: u64,
    /// All fee information
    pub fees: Fees,
    /// Statistical data
    pub state_data: StateData,
    /// Coin vault
    pub coin_vault: Pubkey,
    /// Pc vault
    pub pc_vault: Pubkey,
    /// Coin vault mint
    pub coin_vault_mint: Pubkey,
    /// Pc vault mint
    pub pc_vault_mint: Pubkey,
    /// lp mint
    pub lp_mint: Pubkey,
    /// open_orders key
    pub open_orders: Pubkey,
    /// market key
    pub market: Pubkey,
    /// market program key
    pub market_program: Pubkey,
    /// target_orders key
    pub target_orders: Pubkey,
    /// padding
    pub padding1: [u64; 8],
    /// amm owner key
    pub amm_owner: Pubkey,
    /// pool lp amount
    pub lp_amount: u64,
    /// client order id
    pub client_order_id: u64,
    /// recent epoch
    pub recent_epoch: u64,
    /// padding
    pub padding2: u64,
}

pub const PUBKEY_LENGTH: usize = 32;

// #[derive(Clone, Copy, Debug, Default, PartialEq)]
impl From<&[u8]> for AmmInfo {
    fn from(data: &[u8]) -> Self {
        AmmInfo {
            status: u64::from_le_bytes(data[0..8].try_into().unwrap()),
            nonce: u64::from_le_bytes(data[8..16].try_into().unwrap()),
            order_num: u64::from_le_bytes(data[16..24].try_into().unwrap()),
            depth: u64::from_le_bytes(data[24..32].try_into().unwrap()),
            coin_decimals: u64::from_le_bytes(data[32..40].try_into().unwrap()),
            pc_decimals: u64::from_le_bytes(data[40..48].try_into().unwrap()),
            state: u64::from_le_bytes(data[48..56].try_into().unwrap()),
            reset_flag: u64::from_le_bytes(data[56..64].try_into().unwrap()),
            min_size: u64::from_le_bytes(data[64..72].try_into().unwrap()),
            vol_max_cut_ratio: u64::from_le_bytes(data[72..80].try_into().unwrap()),
            amount_wave: u64::from_le_bytes(data[80..88].try_into().unwrap()),
            coin_lot_size: u64::from_le_bytes(data[88..96].try_into().unwrap()),
            pc_lot_size: u64::from_le_bytes(data[96..104].try_into().unwrap()),
            min_price_multiplier: u64::from_le_bytes(data[104..112].try_into().unwrap()),
            max_price_multiplier: u64::from_le_bytes(data[112..120].try_into().unwrap()),
            sys_decimal_value: u64::from_le_bytes(data[120..128].try_into().unwrap()),
            fees: Fees {
                min_separate_numerator: u64::from_le_bytes(data[128..136].try_into().unwrap()),
                min_separate_denominator: u64::from_le_bytes(data[136..144].try_into().unwrap()),
                trade_fee_numerator: u64::from_le_bytes(data[144..152].try_into().unwrap()),
                trade_fee_denominator: u64::from_le_bytes(data[152..160].try_into().unwrap()),
                pnl_numerator: u64::from_le_bytes(data[160..168].try_into().unwrap()),
                pnl_denominator: u64::from_le_bytes(data[168..176].try_into().unwrap()),
                swap_fee_numerator: u64::from_le_bytes(data[176..184].try_into().unwrap()),
                swap_fee_denominator: u64::from_le_bytes(data[184..192].try_into().unwrap()),
            },
            state_data: StateData {
                need_take_pnl_coin: u64::from_le_bytes(data[192..200].try_into().unwrap()),
                need_take_pnl_pc: u64::from_le_bytes(data[200..208].try_into().unwrap()),
                total_pnl_pc: u64::from_le_bytes(data[208..216].try_into().unwrap()),
                total_pnl_coin: u64::from_le_bytes(data[216..224].try_into().unwrap()),
                pool_open_time: u64::from_le_bytes(data[224..232].try_into().unwrap()),
                padding: [
                    u64::from_le_bytes(data[232..240].try_into().unwrap()),
                    u64::from_le_bytes(data[240..248].try_into().unwrap()),
                ],
                orderbook_to_init_time: u64::from_le_bytes(data[248..256].try_into().unwrap()),
                swap_coin_in_amount: u128::from_le_bytes(data[256..272].try_into().unwrap()),
                swap_pc_out_amount: u128::from_le_bytes(data[272..288].try_into().unwrap()),
                swap_acc_pc_fee: u64::from_le_bytes(data[288..296].try_into().unwrap()),
                swap_pc_in_amount: u128::from_le_bytes(data[296..312].try_into().unwrap()),
                swap_coin_out_amount: u128::from_le_bytes(data[312..328].try_into().unwrap()),
                swap_acc_coin_fee: u64::from_le_bytes(data[328..336].try_into().unwrap()),
            },
            coin_vault: Pubkey::new_from_array(
                data[336..(336 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            pc_vault: Pubkey::new_from_array(data[368..(368 + PUBKEY_LENGTH)].try_into().unwrap()),
            coin_vault_mint: Pubkey::new_from_array(
                data[400..(400 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            pc_vault_mint: Pubkey::new_from_array(
                data[432..(432 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            lp_mint: Pubkey::new_from_array(data[464..(464 + PUBKEY_LENGTH)].try_into().unwrap()),
            open_orders: Pubkey::new_from_array(
                data[496..(496 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            market: Pubkey::new_from_array(data[528..(528 + PUBKEY_LENGTH)].try_into().unwrap()),
            market_program: Pubkey::new_from_array(
                data[560..(560 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            target_orders: Pubkey::new_from_array(
                data[592..(592 + PUBKEY_LENGTH)].try_into().unwrap(),
            ),
            padding1: [
                u64::from_le_bytes(data[624..632].try_into().unwrap()),
                u64::from_le_bytes(data[632..640].try_into().unwrap()),
                u64::from_le_bytes(data[640..648].try_into().unwrap()),
                u64::from_le_bytes(data[648..656].try_into().unwrap()),
                u64::from_le_bytes(data[656..664].try_into().unwrap()),
                u64::from_le_bytes(data[664..672].try_into().unwrap()),
                u64::from_le_bytes(data[672..680].try_into().unwrap()),
                u64::from_le_bytes(data[680..688].try_into().unwrap()),
            ],
            amm_owner: Pubkey::new_from_array(data[688..(688 + PUBKEY_LENGTH)].try_into().unwrap()),
            lp_amount: u64::from_le_bytes(data[720..728].try_into().unwrap()),
            client_order_id: u64::from_le_bytes(data[728..736].try_into().unwrap()),
            recent_epoch: u64::from_le_bytes(data[736..744].try_into().unwrap()),
            padding2: u64::from_le_bytes(data[744..752].try_into().unwrap()),
        }
    }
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
    fn get_name(&self) -> &'static str {
        "Raydium AMM"
    }
    fn get_filters(&self) -> Vec<crate::TransactionParserFilter> {
        vec![crate::TransactionParserFilter::AccountId(
            RAYDIUM_AMM_V4_PROGRAM.to_string(),
        )]
    }
    async fn invoke(
        &self,
        decoded_transaction: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
        _step_utils: &StepUtils,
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
        //skip 1 to skip the root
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
                        //grab the pool account
                        let pool_account = get_pool_account(partial_dec);
                        if let Some(pool_account) = pool_account {
                            pool_pubkeys.insert(pool_account);
                        }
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
                    error!(
                        "Failed to find Raydium AMM V4 pool data for {pool_pubkey} (tx {})",
                        decoded_transaction.get_signature()
                    );
                }
                Some(Err(e)) => {
                    error!(
                        "Failed to decode Raydium AMM V4 pool data for {pool_pubkey} (tx {}): {e}",
                        decoded_transaction.get_signature()
                    );
                }
                Some(Ok(pool)) => {
                    //get the underlying info
                    let u = get_underlying_info(pool_pubkey, &pool, decoded_transaction).await;
                    if let Ok(Some(u)) = u {
                        dooot.push(Dooot::MintUnderlyings(u));
                    } else if let Err(e) = u {
                        error!("Failed to get underlying info for Raydium AMM V4 pool {pool_pubkey} (tx {}): {e}", decoded_transaction.get_signature());
                    }
                }
            }
        }

        //create the token swap for any swap ixs
        for node in ray_ixs {
            let swap = get_token_swap(decoded_transaction, &node);
            if let Ok(Some(swap)) = swap {
                dooot.push(Dooot::Swap(swap));
            } else if let Err(e) = swap {
                error!(
                    "Failed to get token swap for Raydium AMM V4 instruction (tx {}): {e}",
                    decoded_transaction.get_signature()
                );
            }
        }

        Ok(())
    }
}

fn get_pool_account(partial_dec: &UiPartiallyDecodedInstruction) -> Option<&String> {
    if partial_dec.program_id == RAYDIUM_AMM_V4_PROGRAM {
        let disc = bs58::decode(&partial_dec.data).into_vec().ok()?[0];
        match disc {
            //create
            1 => Some(&partial_dec.accounts[4]),
            //add, remove, swaps
            3 | 4 | 9 | 11 => Some(&partial_dec.accounts[1]),
            _ => None,
        }
    } else {
        None
    }
}

fn get_token_swap(
    decoded_transaction: &impl TransactionLike,
    node: &NodeRef<Option<&UiInstruction>>,
) -> Result<Option<SwapDooot>> {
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
        //these are the 2 discriminators for swapping
        9 | 11 => {
            //get the child ixs with token program id
            //these will be the token account transfers
            let child_ixs: Vec<_> = node
                .children()
                .filter_map(|i| {
                    let ix = i.data().unwrap();
                    match ix {
                        UiInstruction::Parsed(UiParsedInstruction::Parsed(a)) => {
                            if a.program_id == TOKEN_PROGRAM_ID
                                || a.program_id == TOKEN_2022_PROGRAM_ID
                            {
                                Some(ix)
                            } else {
                                None
                            }
                        }
                        _ => None,
                    }
                })
                .collect();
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

            //get the parsed object for the token account transfer out
            let (in_mint, in_amt, auth) =
                get_xfer_mint_amount_and_authority(child_ixs[0], decoded_transaction)?;
            //get the parsed object for the token account transfer in
            let (out_mint, out_amt, _) =
                get_xfer_mint_amount_and_authority(child_ixs[1], decoded_transaction)?;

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

            let pool_pubkey = get_pool_account(ix);

            let swap = SwapDooot {
                time: decoded_transaction.get_block_time(),
                program_pubkey: RAYDIUM_AMM_V4_PROGRAM.to_string(),
                swap_auth_pubkey: auth,
                in_mint_pubkey: in_mint,
                out_mint_pubkey: out_mint,
                in_amount: Decimal::from(in_amt),
                out_amount: Decimal::from(out_amt),
                parent_amm_program_pubkey: parent,
                platform_referral_fee: None,
                referring_platform_account_pubkey: None,
                market_pubkey: pool_pubkey.cloned(),
            };

            Some(swap)
        }
        _ => None,
    };
    trace!(
        "Raydium AMM V4 tx {} has swap dooot: {:#?}",
        decoded_transaction.get_signature(),
        swap,
    );
    Ok(swap)
}

fn get_xfer_mint_amount_and_authority(
    ix: &UiInstruction,
    decoded_transaction: &impl TransactionLike,
) -> Result<(String, u64, String)> {
    let obj = match ix {
        UiInstruction::Parsed(UiParsedInstruction::Parsed(a)) => Some(a),
        _ => None,
    }
    .and_then(|p| p.parsed.as_object())
    .and_then(|p| p.get("info"))
    .and_then(|info| info.as_object())
    .ok_or_else(|| anyhow::anyhow!("Cannot get info from parsed ix: {:#?}", ix))?;
    //get the amount for the xfer
    let amt = obj
        .get("amount")
        .and_then(|a| a.as_str())
        .map(|amt| amt.parse::<u64>())
        .ok_or_else(|| anyhow::anyhow!("Cannot get amount from parsed ix: {:#?}", ix))??;
    debug!("Raydium AMM V4 swap instruction has xfer: {:#?}", amt);
    //get the mint for the xfer
    let token_acct = obj
        .get("source")
        .and_then(|s| s.as_str())
        .ok_or_else(|| anyhow::anyhow!("Cannot get token account from parsed ix: {:#?}", ix))?;
    //get the authority for the xfer
    let auth = obj
        .get("authority")
        .and_then(|a| a.as_str().map(|a| a.to_string()))
        .ok_or_else(|| anyhow::anyhow!("Cannot get authority from parsed ix: {:#?}", ix))?;
    let mint = decoded_transaction
        .get_token_account_data_by_key(token_acct)?
        .mint;
    Ok((mint, amt, auth))
}

async fn get_underlying_info(
    pool_pubkey: &String,
    pool: &RaydiumAmmPoolV4,
    decoded_transaction: &impl TransactionLike,
) -> Result<Option<MintUnderlyingDooot>> {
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

    let (oo_base_token_total, oo_quote_token_total) = {
        //get the orderbook orders if the pool is in state Initialized or OrderBookOnly
        //ref: https://github.com/raydium-io/raydium-amm/blob/127cb46d4030b0749459507610064326830efb87/program/src/state.rs#L296
        if pool.status != 1 && pool.status != 5 {
            debug!(
                "Raydium AMM V4 pool {} has no need to use an open orders account",
                pool_pubkey
            );
            //return our tuple of base and quote token totals
            (0_u64, 0_u64)
        } else {
            //get the amount of token in open orders
            let open_orders_bytes = decoded_transaction
                .get_account_data_after(pool.amm_open_orders.to_string().as_str());

            let open_orders_bytes = match open_orders_bytes {
                Ok(None) => {
                    error!(
                        "Failed to find open orders account {} for Raydium AMM V4 pool {}",
                        pool.amm_open_orders, pool_pubkey
                    );
                    return Ok(None);
                }
                Err(e) => {
                    error!(
                        "Failed to decode open orders account {} on market {} for Raydium AMM V4 pool {}: {}",
                        pool.amm_open_orders, pool.serum_market, pool_pubkey, e,
                    );
                    error!(
                        "acct {} didn't match {}",
                        pool.amm_open_orders.to_string(),
                        pool_pubkey
                    );
                    return Ok(None);
                }
                Ok(Some(a)) => a,
            };

            //in code this appears to just be the text "serum", but also in code
            //raydium sets it to 6 from what I could see.  but makes no sense like that.
            let header_byte_count = 5;

            //return our tuple of base and quote token totals
            (
                u64::from_le_bytes(
                    open_orders_bytes[header_byte_count + 80..header_byte_count + 88]
                        .try_into()
                        .unwrap(),
                ),
                u64::from_le_bytes(
                    open_orders_bytes[header_byte_count + 96..header_byte_count + 104]
                        .try_into()
                        .unwrap(),
                ),
            )
        }
    };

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

    let dooot = MintUnderlyingDooot {
        time: decoded_transaction.get_block_time(),
        mint_pubkey: pool.lp_mint_address.to_string(),
        platform_program_pubkey: RAYDIUM_AMM_V4_PROGRAM.to_string(),
        mints,
        mints_qty_per_one_parent,
        total_underlying_amounts,
    };
    trace!(
        "Raydium AMM V4 pool {} has underlying dooot: {:#?}",
        pool_pubkey,
        dooot
    );
    Ok(Some(dooot))
}

impl StateSource for RaydiumAmmV4 {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
    ) {
        let all_accs =
            acct_provider.program_accounts(RAYDIUM_AMM_V4_PROGRAM.try_into().unwrap(), None);
        for acct in all_accs {
            let data = acct.account.data();
            let pool_pk = acct.pubkey;

            if data.len() != 752 {
                continue;
            }

            let pool = AmmInfo::from(data);

            let pool_coin_mint = pool.coin_vault_mint;
            let pool_pc_mint = pool.pc_vault_mint;
            let pool_lp_mint = pool.lp_mint;
            let pool_coin_vault_mint = pool.coin_vault;
            let pool_pc_vault_mint = pool.pc_vault;

            let lp_info_dooot = Dooot::LPInfoGState(LPInfoGStateDooot {
                pool: pool_pk.to_string(),
                program: RAYDIUM_AMM_V4_PROGRAM.to_string(),
                lp_mint: Some(pool_lp_mint.to_string()),
                underlyings: vec![
                    LPInfoUnderlyingMintVault {
                        mint: pool_coin_mint.to_string(),
                        vault: pool_coin_vault_mint.to_string(),
                    },
                    LPInfoUnderlyingMintVault {
                        mint: pool_pc_mint.to_string(),
                        vault: pool_pc_vault_mint.to_string(),
                    },
                ],
                curve_type: CurveType::ConstantProduct,
            });
            tx.send(lp_info_dooot).unwrap();
        }
    }

    fn get_name(&self) -> &'static str {
        "RaydiumAMMV4"
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, rc::Rc};

    use solana_client::nonblocking::rpc_client::RpcClient;
    use step_ingestooor_sdk::{
        decoded_transaction::DecodedTransaction, structs::simple_mem_cache::SimpleMemCache,
    };

    use crate::TransactionParserTrait;

    use super::*;

    #[tokio::test]
    async fn raydium_swaps() {
        let rpc = RpcInstance::new(RpcClient::new(
            "https://api.mainnet-beta.solana.com/".into(),
        ));
        let cache = Arc::new(Mutex::new(SimpleMemCache::new("".into()).await));

        let txn_json = fs::read("./tests/raydium/swap.json").unwrap();
        let txn = serde_json::from_slice::<DecodedTransaction>(&txn_json).unwrap();
        let step_utils = Rc::new(StepUtils::new(None));

        let mut dooot = vec![];
        let parser = RaydiumAmmV4;

        parser
            .invoke(&txn, &mut dooot, cache.clone(), rpc, &step_utils)
            .await
            .unwrap();

        assert_eq!(dooot.len(), 2);
    }
}
