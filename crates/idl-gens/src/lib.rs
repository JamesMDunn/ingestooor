use anchor_lang::solana_program::pubkey::Pubkey;
use step_ingestooor_sdk::trait_defs::discriminatable::Discriminatable;

pub static ID: Pubkey = Pubkey::new_from_array([0u8; 32]);

pub mod kamino_lend_gen;
pub mod marginfi_gen;
pub mod meteora_amm_gen;
pub mod meteora_dlmm_gen;
pub mod meteora_farms_gen;

pub mod jup_v6_gen {
    declare_id!("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4");
    anchor_gen::generate_cpi_crate!(idl_path = "./jup_v6.json");
}

pub mod step_staking_gen {
    declare_id!("Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB");
    anchor_gen::generate_cpi_crate!(idl_path = "./step_staking.json");
}

pub mod solayer_avs_gen {
    declare_id!("endoLNCKTqDn8gSVnN2hDdpgACUPWHZTwoYnnMybpAT");
    anchor_gen::generate_cpi_crate!(idl_path = "./solayer_avs.json");
}

pub mod solayer_restake_gen {
    declare_id!("sSo1iU21jBrU9VaJ8PJib1MtorefUV4fzC9GURa2KNn");
    anchor_gen::generate_cpi_crate!(idl_path = "./solayer_restake.json");
}

pub mod tr_referrals_gen {
    declare_id!("REFER4ZgmyYx9c6He5XfaTMiGfdLwRnkV4RPp9t9iF3");
    anchor_gen::generate_cpi_crate!(idl_path = "./tr_referrals.json");
}

pub mod kamino_vaults_gen {
    #![allow(non_camel_case_types)]
    declare_id!("6LtLpnUFNByNXLyCoK9wA2MykKAmQNZKBdY8s47dehDc");
    anchor_gen::generate_cpi_crate!(idl_path = "./kamino_vaults.json");
}

pub mod atrix_v1_gen {
    declare_id!("HvwYjjzPbXWpykgVZhqvvfeeaSraQVnTiQibofaFw9M7");
    anchor_gen::generate_cpi_crate!(
        idl_path = "./atrix_v1.json",
        borsh(PoolAccount, PlacedOrder),
    );
}

pub mod openbook_v2_gen {
    declare_id!("opnb2LAfJYbRMAHHvqjCwQxanZn7ReEHp1k81EohpZb");
    anchor_gen::generate_cpi_crate!(idl_path = "./openbook_v2.json",);
}

pub mod orca_whirlies_gen {
    declare_id!("whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc");
    anchor_gen::generate_cpi_crate!(idl_path = "./orca_whirlies.json");
}

pub mod raydium_clmm_gen {
    declare_id!("CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK");
    anchor_gen::generate_cpi_crate!(idl_path = "./raydium_clmm.json");
}

pub mod meteora_vaults_gen {
    declare_id!("24Uqj9JCLxUeoC3hGfh5W3s9FM9uCHDS2SG3LYwBpyTi");
    anchor_gen::generate_cpi_crate!(idl_path = "./meteora_vaults.json");
}

pub mod raydium_v6_gen {
    declare_id!("CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C");
    anchor_gen::generate_cpi_crate!(
        idl_path = "./raydium_v6.json",
        zero_copy_unsafe(PoolState),
        packed_representation(PoolState),
    );
}

pub mod marinade_finance_gen {
    declare_id!("MarBmsSgKXdrN1egZf5sqe1TMai9K1rChYNDJgjq7aD");
    anchor_gen::generate_cpi_crate!(idl_path = "./marinade_finance.json");
}

pub mod drift_gen {
    declare_id!("dRiftyHA39MWEi3m9aunc5MzRF1JYuBsbn6VPcn33UH");
    anchor_gen::generate_cpi_crate!(
        idl_path = "./drift.json",
        borsh(
            OracleSource,
            MarketStatus,
            HistoricalOracleData,
            HistoricalIndexData,
            PoolBalance,
            InsuranceFundStake,
            SpotMarket,
            InsuranceFund,
        ),
    );
}

pub mod reward_options {
    declare_id!("RopsJ74nrtcsk9iND8CFFNjn5mxf1tFzF3RhMPJ3CdV");
    anchor_gen::generate_cpi_crate!(
        idl_path = "./reward_options.json",
        borsh(CallOptionDistributor),
    );
}

pub mod flash_trade_gen {
    declare_id!("FLASH6Lo6h3iasJKWDs2F8TkW2UKf3s15C8PMGuVfgBn");
    anchor_gen::generate_cpi_crate!(idl_path = "./flash_trade.json");
}
