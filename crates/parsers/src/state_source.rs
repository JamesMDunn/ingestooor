use std::hash::Hash;
use std::sync::mpsc::SyncSender;

use enum_dispatch::enum_dispatch;
use solana_sdk::account::{AccountSharedData, ReadableAccount};
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_sdk::schema::Schema;

use crate::lending::marginfi::Marginfi;
use crate::mint_metadata::metaplex::token_metadata_program::MetaplexTokenMetadata;
use crate::mint_underlyings::stake_pool::StakePool;
use crate::misc::tr_referrals::TeamRaccoonsReferrals;
use crate::system::sol_balance::SolBalance;

pub struct StateSourceParserManager;

impl StateSourceParserManager {
    fn all_parsers() -> Vec<StateSourcingParser> {
        // Add all parsers that support StateSource here
        vec![
            StateSourcingParser::from(TeamRaccoonsReferrals),
            StateSourcingParser::from(Marginfi),
            StateSourcingParser::from(StakePool),
            StateSourcingParser::from(Marginfi),
            StateSourcingParser::from(SolBalance),
            StateSourcingParser::from(MetaplexTokenMetadata),
        ]
    }

    pub fn get_parser_by_name(name: &str) -> Option<StateSourcingParser> {
        Self::all_parsers()
            .into_iter()
            .find(|p| <StateSourcingParser>::get_name(p) == name)
    }
}

#[enum_dispatch]
#[allow(async_fn_in_trait)]
pub trait StateSource {
    async fn get_state(
        &self,
        config: Option<String>,
        acct_provider: impl AccountProvider,
        tx: SyncSender<Schema>,
    ) -> anyhow::Result<()>;

    fn get_name(&self) -> &'static str;
}

#[enum_dispatch(StateSource)]
pub enum StateSourcingParser {
    TeamRaccoonsReferrals,
    Marginfi,
    StakePool,
    SolBalance,
    MetaplexTokenMetadata,
}
pub struct AccountProviderAccount {
    pub pubkey: Pubkey,
    pub account: AccountSharedData,
}

impl Hash for AccountProviderAccount {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.pubkey.hash(state);
    }
}

impl Eq for AccountProviderAccount {}

impl PartialEq for AccountProviderAccount {
    fn eq(&self, other: &Self) -> bool {
        self.pubkey == other.pubkey
    }
}

pub trait AccountProvider {
    fn get_block_time(&self) -> i64;
    fn all_accounts(&self) -> impl Iterator<Item = AccountProviderAccount>;
    fn program_accounts(
        &self,
        program_id: Pubkey,
        discriminator: Option<&[u8]>,
    ) -> impl Iterator<Item = AccountProviderAccount> {
        let disc_len = discriminator.map_or(0, |a| a.len());
        self.all_accounts().filter(move |a| {
            a.account.owner() == &program_id
                && (discriminator.is_none()
                    || &a.account.data()[0..disc_len] == discriminator.unwrap())
        })
    }
}
