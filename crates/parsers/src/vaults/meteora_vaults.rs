use solana_sdk::pubkey;
use solana_sdk::pubkey::Pubkey;
use step_ingestooor_idl_gens::meteora_vaults_gen::Vault;

pub const METEORA_VAULTS_PROGRAM_ID: &str = "24Uqj9JCLxUeoC3hGfh5W3s9FM9uCHDS2SG3LYwBpyTi";
pub const METEORA_VAULTS_PROGRAM_ID_PK: Pubkey =
    pubkey!("24Uqj9JCLxUeoC3hGfh5W3s9FM9uCHDS2SG3LYwBpyTi");
pub const VAULT_ACCOUNT_DISCRIMINATOR: [u8; 8] = [0xd3, 0x08, 0xe8, 0x2b, 0x02, 0x98, 0x75, 0x77];

pub struct MeteoraVaults;

impl MeteoraVaults {
    pub const LOCKED_PROFIT_DEGRADATION_DENOMINATOR: u128 = 1_000_000_000_000;

    /// Ripped from https://github.com/mercurial-finance/vault-sdk/blob/main/ts-client/src/vault/helper/index.ts#L33
    pub fn get_withdrawable_amount(vault: &Vault, current_time: u64) -> Option<u64> {
        let duration =
            u128::from(current_time.checked_sub(vault.locked_profit_tracker.last_report)?);
        let locked_profit_degradation =
            u128::from(vault.locked_profit_tracker.locked_profit_degradation);
        let locked_fund_ratio = duration.checked_mul(locked_profit_degradation)?;

        if locked_fund_ratio > Self::LOCKED_PROFIT_DEGRADATION_DENOMINATOR {
            return Some(0);
        }
        let locked_profit = u128::from(vault.locked_profit_tracker.last_updated_locked_profit);

        let locked_profit = (locked_profit
            .checked_mul(Self::LOCKED_PROFIT_DEGRADATION_DENOMINATOR - locked_fund_ratio)?)
        .checked_div(Self::LOCKED_PROFIT_DEGRADATION_DENOMINATOR)?;
        let locked_profit = u64::try_from(locked_profit).ok()?;

        vault.total_amount.checked_sub(locked_profit)
    }

    pub fn derive_vault_ata_pk(vault_key: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[b"token_vault", vault_key.as_ref()],
            &METEORA_VAULTS_PROGRAM_ID_PK,
        )
        .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derive_vault_ata_pk() {
        let vault_key = pubkey!("FERjPVNEa7Udq8CEv68h6tPL46Tq7ieE49HrE2wea3XT");
        let expected_key = pubkey!("HZeLxbZ9uHtSpwZC3LBr4Nubd14iHwz7bRSghRZf5VCG");

        assert_eq!(MeteoraVaults::derive_vault_ata_pk(&vault_key), expected_key);
    }
}
