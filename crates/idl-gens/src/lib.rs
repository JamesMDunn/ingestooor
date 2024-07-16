use anchor_lang::solana_program::pubkey::Pubkey;

pub static ID: Pubkey = Pubkey::new_from_array([0u8; 32]);

pub mod jup_v6_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./jup_v6.json");
}

pub mod step_staking_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./step_staking.json");
}

pub mod tr_referrals_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./tr_referrals.json");
}

pub mod kamino_vaults_gen {
    #![allow(non_camel_case_types)]
    anchor_gen::generate_cpi_crate!(idl_path = "./kamino_vaults.json");
}

pub mod openbook_v2_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./openbook_v2.json",);
}

pub mod marginfi_gen {
    use fixed::types::I80F48;

    anchor_gen::generate_cpi_crate!(
        idl_path = "./marginfi.json",
        c_representation(BankConfigCompact, InterestRateConfigCompact),
        u8_representation(BankOperationalState, OracleSetup),
        u64_representation(RiskTier)
    );

    impl From<WrappedI80F48> for I80F48 {
        fn from(wrapped: WrappedI80F48) -> I80F48 {
            I80F48::from_bits(wrapped.value)
        }
    }
}

pub mod meteora_dlmm_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./meteora_dlmm.json");
}

pub mod orca_whirlies_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./orca_whirlies.json");
}

pub mod raydium_clmm_gen {
    anchor_gen::generate_cpi_crate!(idl_path = "./raydium_clmm.json");
}
