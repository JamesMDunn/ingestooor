use crate::staking::marinade::SOL_MINT;
use crate::state_source::{AccountProvider, AccountProviderAccount, StateSource};
use crate::{TransactionParserFilter, TransactionParserTrait};
use anyhow::{anyhow, Ok};
use async_trait::async_trait;
use borsh::BorshDeserialize;
use num_traits::ToPrimitive;
use rust_decimal::Decimal;
use solana_sdk::account::ReadableAccount;
use solana_sdk::{program_pack::Pack, pubkey::Pubkey};
use solana_transaction_status::UiPartiallyDecodedInstruction;
use spl_token::state::Mint;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::string::ToString;
use std::sync::mpsc::SyncSender;
use step_ingestooor_idl_gens::jupiter_perp_gen::jup_perps::accounts::{Custody, Pool};
use step_ingestooor_sdk::dooot::yield_bearing::YieldBearingGlobalDooot;
use step_ingestooor_sdk::dooot::{Dooot, MintUnderlyingsGlobalDooot};
use step_ingestooor_sdk::utils::util_fns::{
    convert_blocktime_to_micros, get_partially_decoded_variant,
};
use step_ingestooor_sdk::{
    trait_defs::cache::TimeSeriesCacheLike, trait_defs::transaction::TransactionLike,
    utils::step_utils::StepUtils,
};

pub struct JLP;
const JLP_MINT: &str = "27G8MtK7VtTcCHkpASjSDdkWWYfoqT6ggEuKidVJidD4";
const PERPETUALS_PROGRAM_ID: &str = "PERPHjGBqRHArX4DySjwM6UJHiR3sWAatqfdBS2qQJu";
const POOL_STATE_PK: &str = "5BUwFW4nRbftYTDMbgxykoFWqWHPzahFSNAaaaJtVKsq";

#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
enum Token {
    Usdc,
    Sol,
    Usdt,
    Wbtc,
    Weth,
}

impl Token {
    fn all() -> &'static [Token] {
        use Token::*;
        static ALL: [Token; 5] = [Usdc, Sol, Usdt, Wbtc, Weth];
        &ALL
    }
    // the index into your `part_dec.accounts[...]`
    fn acct_idx(&self) -> usize {
        match self {
            Token::Usdc => 17,
            Token::Sol => 14,
            Token::Usdt => 18,
            Token::Wbtc => 16,
            Token::Weth => 15,
        }
    }
    fn decimals(&self) -> u8 {
        match self {
            Token::Usdc => 6,
            Token::Sol => 9,
            Token::Usdt => 6,
            Token::Wbtc => 8,
            Token::Weth => 8,
        }
    }

    fn mint_address(&self) -> &'static str {
        match self {
            Token::Usdc => "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            Token::Sol => SOL_MINT,
            Token::Usdt => "Es9vMFrzaCERv7rhbGX2h7LCcTnPvxXqqzqfHWTyoYR",
            Token::Wbtc => "9n4nbM75f5Ui33ZbPYXn59EwSgE8CGsHtAeTH5YFeJ9E",
            Token::Weth => "7vfCXTUXx5WJV2o5aH8uG8Urx8eVrqQD5oKU68ecj4Mu",
        }
    }
    fn custody_address(&self) -> &'static str {
        match self {
            Token::Usdc => "G18jKKXQwBbrHeiK3C9MRXhkHsLHf7XgCSisykV46EZa",
            Token::Sol => "7xS2gz2bTp3fwCC7knJvUWTEU9Tycczu6VhJYKgi1wdz",
            Token::Usdt => "4vkNeXiYEUizLdrpdPS1eC2mccyM4NUPRtERrk6ZETkk",
            Token::Wbtc => "5Pv3gM9JrFFH883SWAhvJC9RPYmo8UNxuFtv5bMMALkm",
            Token::Weth => "AQCGyheWPLeo6Qp9WpYS9m3Qj479t7R636N9ey1rEjEn",
        }
    }

    pub fn custodies() -> Vec<String> {
        Token::all()
            .iter()
            .map(|tok| tok.custody_address().to_string())
            .collect()
    }
}

impl JLP {
    fn all_custodies_present(part_dec: &UiPartiallyDecodedInstruction) -> bool {
        let acct_strs: Vec<String> = part_dec.accounts.iter().map(|pk| pk.to_string()).collect();

        Token::custodies()
            .iter()
            .all(|want: &String| acct_strs.contains(want))
    }
    fn fetch_custody_assets(
        idx: usize,
        part_dec: &UiPartiallyDecodedInstruction,
        txn: &impl TransactionLike,
    ) -> anyhow::Result<(u64, u64)> {
        let acc = &part_dec.accounts[idx];
        let data = txn
            .get_account_data_after(&acc.to_string())?
            .ok_or_else(|| anyhow!("missing custody account {}", idx))?;
        let c: Custody = Custody::deserialize(&mut &data[8..])
            .map_err(|e| anyhow!("custody deserialize failed: {}", e))?;
        Ok((c.assets.owned, c.assets.locked))
    }

    fn fetch_jlp_mint_info(txn: &impl TransactionLike) -> anyhow::Result<(u64, u8)> {
        let data = txn
            .get_account_data_after(JLP_MINT)?
            .ok_or_else(|| anyhow!("missing mint account {}", JLP_MINT))?;
        let m = Mint::unpack(&data).map_err(|e| anyhow!("mint unpack failed: {}", e))?;
        Ok((m.supply, m.decimals))
    }

    fn get_mint_underlyings_global(
        part_dec: &UiPartiallyDecodedInstruction,
        txn: &impl TransactionLike,
    ) -> anyhow::Result<(HashMap<String, f64>, HashMap<String, Decimal>)> {
        let (supply_raw, supply_dec) = Self::fetch_jlp_mint_info(txn)?;
        let jlp_supply = supply_raw as f64 / 10f64.powi(supply_dec as i32);
        if jlp_supply == 0.0 {
            return Err(anyhow!("JLP supply is zero"));
        }

        let mut per_parent = HashMap::new();
        let mut totals = HashMap::new();

        for &tok in Token::all() {
            let idx = tok.acct_idx();
            let dec = tok.decimals();
            let mint = tok.mint_address().to_string();

            let (owned, _) = Self::fetch_custody_assets(idx, part_dec, txn)?;
            totals.insert(mint.clone(), Decimal::from(owned));
            let hr_amount = owned as f64 / 10f64.powi(dec as i32);
            per_parent.insert(mint.clone(), hr_amount / jlp_supply);
        }

        Ok((per_parent, totals))
    }
}
#[async_trait]
impl TransactionParserTrait for JLP {
    fn get_name(&self) -> &'static str {
        "JLP"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            PERPETUALS_PROGRAM_ID.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        dooot: &mut Vec<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
        _step_utils: &StepUtils,
    ) -> anyhow::Result<()> {
        for ix in txn.get_flattened_ixs() {
            if ix.get_ix_program_id(txn) != PERPETUALS_PROGRAM_ID {
                continue;
            }

            let Some(part_dec) = get_partially_decoded_variant(ix.instruction) else {
                continue;
            };
            if !Self::all_custodies_present(part_dec) {
                continue;
            };
            if part_dec.accounts.contains(&POOL_STATE_PK.to_string()) {
                let pre_data = txn
                    .get_account_data_before(POOL_STATE_PK)?
                    .ok_or_else(|| anyhow!("missing pool state"))?;
                let post_data = txn
                    .get_account_data_after(POOL_STATE_PK)?
                    .ok_or_else(|| anyhow!("missing pool state"))?;
                if post_data == pre_data {
                    continue;
                }
                let pool_acc = Pool::deserialize(&mut &post_data[8..])?;
                let apr_u64 = pool_acc.pool_apr.fee_apr_bps;
                let apr_dec = Decimal::from(apr_u64)
                    .checked_div(Decimal::new(100, 0))
                    .expect("failed to divide");
                let apr_f64 = apr_dec.to_f64().expect("failed to convert apr_dec"); //weekly apr
                let apr_dooot = YieldBearingGlobalDooot {
                    time: txn.get_block_time(),
                    yield_bearing_mint: JLP_MINT.to_string(),
                    program_pubkey: PERPETUALS_PROGRAM_ID.to_string(),
                    apr: apr_f64,
                };
                dooot.push(Dooot::YieldBearingGlobal(apr_dooot));
            }

            let (per_parent, totals) = Self::get_mint_underlyings_global(part_dec, txn)?;

            let mints: Vec<String> = Token::all()
                .iter()
                .map(|tok| tok.mint_address().to_string())
                .collect();

            let mints_qty_per_one_parent: Vec<f64> = mints
                .iter()
                .map(|mint| {
                    per_parent
                        .get(mint)
                        .copied()
                        .expect("ratio exists for all tokens")
                })
                .collect();

            let total_underlying_amounts: Vec<Decimal> = mints
                .iter()
                .map(|mint| {
                    totals
                        .get(mint)
                        .cloned()
                        .expect("total exists for all tokens")
                })
                .collect();

            let jlp_dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
                time: txn.get_block_time(),
                mint_pubkey: JLP_MINT.to_string(),
                platform_program_pubkey: PERPETUALS_PROGRAM_ID.to_string(),
                mints,
                mints_qty_per_one_parent,
                total_underlying_amounts,
                discriminant_id: JLP_MINT.to_string(),
            });
            dooot.push(jlp_dooot);
        }

        Ok(())
    }
}

impl StateSource for JLP {
    fn get_state(
        &self,
        _config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Dooot>,
        _ts_cache: &impl TimeSeriesCacheLike,
    ) -> anyhow::Result<()> {
        let timestamp = convert_blocktime_to_micros(acct_provider.get_block_time(), Some(0), None)?;
        let mut wanted: HashSet<Pubkey> = Token::custodies()
            .into_iter()
            .map(|s| Pubkey::from_str(&s).expect("failed to parse pubkey"))
            .collect();

        wanted.insert(Pubkey::from_str(JLP_MINT)?);
        let all_accs: Vec<AccountProviderAccount> = acct_provider
            .all_accounts()
            .filter(|acct| wanted.contains(&acct.pubkey))
            .collect();

        let mut owned_map: HashMap<Token, u64> = HashMap::new();
        let mut mints = Vec::with_capacity(5);
        let mut ratios = Vec::with_capacity(5);
        let mut totals = Vec::with_capacity(5);

        for acct in all_accs {
            let mut jlp_supply = 0.0;
            for &tok in Token::all() {
                let data = acct.account.data();
                let c: Custody = Custody::deserialize(&mut &data[8..])?;
                owned_map.insert(tok, c.assets.owned);
            }

            if acct.pubkey.to_string() == JLP_MINT {
                let mint_acc = &acct.account.data();
                let mint = Mint::unpack(mint_acc)?;
                jlp_supply = mint.supply as f64 / 10f64.powi(mint.decimals as i32);
            }

            for &tok in Token::all() {
                let raw = owned_map[&tok];
                let dec = tok.decimals() as i32;
                let hr = raw as f64 / 10f64.powi(dec);

                mints.push(tok.mint_address().to_string());
                totals.push(Decimal::from(raw));
                ratios.push(hr / jlp_supply);
            }
        }
        let dooot = Dooot::MintUnderlyingsGlobal(MintUnderlyingsGlobalDooot {
            time: timestamp,
            mint_pubkey: JLP_MINT.to_string(),
            platform_program_pubkey: PERPETUALS_PROGRAM_ID.to_string(),
            mints,
            mints_qty_per_one_parent: ratios,
            total_underlying_amounts: totals,
            discriminant_id: JLP_MINT.to_string(),
        });
        tx.send(dooot)?;

        Ok(())
    }

    fn get_name(&self) -> &'static str {
        "JLP"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use step_ingestooor_sdk::decoded_transaction::DecodedTransaction;
    use step_ingestooor_sdk::utils::test_utils::init_test_extras_bare;
    use TransactionParserTrait;

    #[tokio::test]
    async fn invoke_test() {
        let path = "./tests/jlp/jlp.json";
        let message_json = fs::read_to_string(path).unwrap();
        let f_json: DecodedTransaction = DecodedTransaction::from_rabbit_message_json(
            serde_json::from_str(&message_json).unwrap(),
        )
        .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JLP = JLP;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 0); // if pool acc didnt change or the 5 custody acc doesnt exist, that means we'll getting 0 dooot.
    }
    #[tokio::test]
    async fn add_liq() {
        let path = "./tests/jlp/jlp-add-liq.json";
        let message_json = fs::read_to_string(path).unwrap();
        let f_json: DecodedTransaction = DecodedTransaction::from_rabbit_message_json(
            serde_json::from_str(&message_json).unwrap(),
        )
        .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JLP = JLP;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        assert_eq!(dooot.len(), 2);
    }

    #[tokio::test]
    async fn remove_liq() {
        let path = "./tests/jlp/jlp-rem-liq.json";
        let message_json = fs::read_to_string(path).unwrap();
        let f_json: DecodedTransaction = DecodedTransaction::from_rabbit_message_json(
            serde_json::from_str(&message_json).unwrap(),
        )
        .unwrap();
        let (step_utils, cache) = init_test_extras_bare().await;
        let mut dooot = vec![];
        let parser: JLP = JLP;
        parser
            .invoke(&f_json, &mut dooot, &cache, &step_utils)
            .await
            .unwrap();
        println!("{:#?}", dooot);
        assert_eq!(dooot.len(), 2);
    }
}
