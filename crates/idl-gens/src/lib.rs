use anchor_lang::declare_program;
use anchor_lang::solana_program::pubkey::Pubkey;
use step_ingestooor_sdk::trait_defs::discriminatable::Discriminatable;
pub static ID: Pubkey = Pubkey::new_from_array([0u8; 32]);

pub mod kamino_lend_gen;
pub mod marginfi_gen;
pub mod meteora_amm_gen;
pub mod meteora_dlmm_gen;
pub mod meteora_farms_gen;

pub mod jup_v6_gen {
    use anchor_lang::declare_program;
    declare_program!(jup_v6);
}

pub mod step_staking_gen {
    use anchor_lang::declare_program;
    declare_program!(step_staking);
}

pub mod solayer_avs_gen {
    use anchor_lang::declare_program;
    declare_program!(solayer_avs);
}

pub mod solayer_restake_gen {
    use anchor_lang::declare_program;
    declare_program!(solayer_restake);
}

pub mod tr_referrals_gen {
    use anchor_lang::declare_program;
    declare_program!(tr_referrals);
}

pub mod kamino_vaults_gen {
    use anchor_lang::declare_program;
    declare_program!(kamino_vaults);
}

pub mod atrix_v1_gen {
    use anchor_lang::declare_program;
    declare_program!(atrix_v1);
}

pub mod openbook_v2_gen {
    use anchor_lang::declare_program;
    declare_program!(openbook_v2);
}

pub mod orca_whirlies_gen {
    use anchor_lang::declare_program;
    declare_program!(orca_whirlies);
}

pub mod raydium_clmm_gen {
    use anchor_lang::declare_program;
    declare_program!(raydium_clmm);
}

pub mod meteora_vaults_gen {
    use anchor_lang::declare_program;
    declare_program!(meteora_vaults);
}

pub mod raydium_v6_gen {
    use anchor_lang::declare_program;
    declare_program!(raydium_v6);
}

pub mod marinade_finance_gen {
    use anchor_lang::declare_program;
    declare_program!(marinade_finance);
}

pub mod drift_gen {
    use anchor_lang::declare_program;
    declare_program!(drift);
}

pub mod reward_options {
    use anchor_lang::declare_program;
    declare_program!(reward_options);
}
