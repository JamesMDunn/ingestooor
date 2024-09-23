use anchor_lang::solana_program::pubkey::Pubkey;

pub static ID: Pubkey = Pubkey::new_from_array([0u8; 32]);

pub mod kamino_lend_gen;
pub mod marginfi_gen;
pub mod meteora_dlmm_gen;

pub mod jup_v6_gen {
    declare_id!("JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4");
    anchor_gen::generate_cpi_crate!(idl_path = "./jup_v6.json");
}

pub mod step_staking_gen {
    declare_id!("Stk5NCWomVN3itaFjLu382u9ibb5jMSHEsh6CuhaGjB");
    anchor_gen::generate_cpi_crate!(idl_path = "./step_staking.json");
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

pub mod atrix_v1_gen {
    declare_id!("HvwYjjzPbXWpykgVZhqvvfeeaSraQVnTiQibofaFw9M7");
    anchor_gen::generate_cpi_crate!(
        idl_path = "./atrix_v1.json",
        borsh(PoolAccount, PlacedOrder),
        // zero_copy(PoolAccount, PlacedOrder),
        // c_representation(PoolAccount, PlacedOrder),
    );
}

//our fork of anchor gen requires this at crate root
//because all accounts implement it
pub trait Discriminatable {
    fn discriminator() -> (&'static Pubkey, &'static [u8]);
}

pub trait RefFromByteRef {
    fn from_bytes(bytes: &[u8]) -> Result<&Self, bytemuck::PodCastError>;
}

impl<T> RefFromByteRef for T
where
    T: bytemuck::Pod,
{
    fn from_bytes(bytes: &[u8]) -> Result<&Self, bytemuck::PodCastError> {
        bytemuck::try_from_bytes(bytes)
    }
}
