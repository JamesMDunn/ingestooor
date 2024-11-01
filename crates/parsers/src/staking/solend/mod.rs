mod common;
mod error;
pub mod parser;
mod rate;
mod rate_limiter;
mod solend_decimal;
mod state;

pub use common::*;
pub use error::*;
pub use rate::*;
pub use rate_limiter::*;
pub use solend_decimal::*;

use solana_sdk::msg;
use solana_sdk::program_error::ProgramError;

//helpers
fn pack_solend_decimal(solend_decimal: SolendDecimal, dst: &mut [u8; 16]) {
    *dst = solend_decimal
        .to_scaled_val()
        .expect("SolendDecimal cannot be packed")
        .to_le_bytes();
}

fn unpack_solend_decimal(src: &[u8; 16]) -> SolendDecimal {
    SolendDecimal::from_scaled_val(u128::from_le_bytes(*src))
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
