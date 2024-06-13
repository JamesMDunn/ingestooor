pub mod jup_v6_gen {
    anchor_gen::generate_cpi_crate!("./jup_v6.json");
}

pub mod step_staking_gen {
    anchor_gen::generate_cpi_crate!("./step_staking.json");
}

pub mod kamino_vaults_gen {
    anchor_gen::generate_cpi_crate!("./kamino_vaults.json");
}

pub mod marginfi_gen {
    use fixed::types::I80F48;

    anchor_gen::generate_cpi_crate!("./marginfi.json");

    impl From<WrappedI80F48> for I80F48 {
        fn from(wrapped: WrappedI80F48) -> I80F48 {
            I80F48::from_bits(wrapped.value)
        }
    }
}
