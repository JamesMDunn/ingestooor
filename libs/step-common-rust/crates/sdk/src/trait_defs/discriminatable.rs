use solana_sdk::pubkey::Pubkey;

pub trait Discriminatable {
    fn discriminator() -> (&'static Pubkey, &'static [u8]);
}
