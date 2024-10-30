mod common;
mod decimal;
mod error;
pub mod parser;
mod rate;
mod rate_limiter;

pub use common::*;
pub use decimal::*;
pub use error::*;
pub use rate::*;
pub use rate_limiter::*;

use solana_sdk::msg;
use solana_sdk::program_error::ProgramError;

//helpers
fn pack_decimal(decimal: Decimal, dst: &mut [u8; 16]) {
    *dst = decimal
        .to_scaled_val()
        .expect("Decimal cannot be packed")
        .to_le_bytes();
}

fn unpack_decimal(src: &[u8; 16]) -> Decimal {
    Decimal::from_scaled_val(u128::from_le_bytes(*src))
}
fn unpack_bool(src: &[u8; 1]) -> Result<bool, ProgramError> {
    match u8::from_le_bytes(*src) {
        0 => Ok(false),
        1 => Ok(true),
        _ => {
            msg!("Boolean cannot be unpacked");
            Err(ProgramError::InvalidAccountData)
        }
    }
}
