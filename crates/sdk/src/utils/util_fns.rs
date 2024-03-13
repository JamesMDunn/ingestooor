use anyhow::{anyhow, Result};
use base64::prelude::*;
use solana_sdk::{program_pack::Pack, pubkey::Pubkey};
use solana_transaction_status::{
    parse_instruction::ParsedInstruction, UiInstruction, UiParsedInstruction,
    UiPartiallyDecodedInstruction,
};
use spl_token::state::Mint;
use tokio::sync::MutexGuard;

use crate::{cache::CacheManager, rpc::RpcInstance, utils::constants::TOKEN_2022_PROGRAM_ID};

#[inline]
pub fn get_program_id_of_ix(ix: &UiInstruction) -> Option<String> {
    match ix {
        UiInstruction::Parsed(p) => match p {
            UiParsedInstruction::Parsed(parsed) => Some(parsed.program_id.clone()),
            UiParsedInstruction::PartiallyDecoded(partial_dec) => {
                Some(partial_dec.program_id.clone())
            }
        },
        UiInstruction::Compiled(_) => None,
    }
}

#[inline]
pub fn get_stack_height_of_ix(ix: &UiInstruction) -> Option<&u32> {
    match ix {
        UiInstruction::Parsed(p) => match p {
            UiParsedInstruction::Parsed(parsed) => parsed.stack_height.as_ref(),
            UiParsedInstruction::PartiallyDecoded(partial_dec) => partial_dec.stack_height.as_ref(),
        },
        UiInstruction::Compiled(comp) => comp.stack_height.as_ref(),
    }
}

#[inline]
pub fn get_partially_decoded_variant(ix: &UiInstruction) -> Option<&UiPartiallyDecodedInstruction> {
    match ix {
        UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(ix)) => Some(ix),
        _ => None,
    }
}

#[inline]
pub fn get_parsed_variant(ix: &UiInstruction) -> Option<&ParsedInstruction> {
    match ix {
        UiInstruction::Parsed(UiParsedInstruction::Parsed(ix)) => Some(ix),
        _ => None,
    }
}

#[inline]
pub fn get_spl_version_from_program_id(program_id: &str) -> i16 {
    if program_id == TOKEN_2022_PROGRAM_ID {
        2
    } else {
        1
    }
}

/// Unpacks a mint without the strict 82 byte requirement. Useful for getting basic info for token22s
///
/// Will fail if the slice is too small, of course
#[inline]
pub fn unpack_mint_any_size(data: &[u8]) -> Result<Mint> {
    let first_82 = data
        .get(0..82)
        .ok_or_else(|| anyhow!("Slice too small for mint"))?;
    Ok(Mint::unpack_unchecked(first_82)?)
}

#[inline]
pub fn decode_base64_data(data: &str) -> Result<Vec<u8>> {
    let decoded = BASE64_STANDARD.decode(data)?;
    Ok(decoded)
}

#[inline]
pub fn decode_base64_compressed_data(data: &str) -> Result<Vec<u8>> {
    let decoded = BASE64_STANDARD.decode(data)?;
    let decompressed = zstd::decode_all(decoded.as_slice())?;
    Ok(decompressed)
}

pub async fn get_mint_decimals(
    mint: &Pubkey,
    cache: &mut MutexGuard<'_, CacheManager>,
    connection: &RpcInstance,
) -> Result<u8> {
    let cache_key = format!("common:mint:{mint}:decimals");
    let ttl = None;
    cache
        .get_or_set_basic(&cache_key, ttl, || async {
            let mint_data = connection.get_account_data(mint).await?;
            let mint_acct = unpack_mint_any_size(&mint_data)?;
            Ok(mint_acct.decimals)
        })
        .await
}

pub async fn get_mint(
    mint: &Pubkey,
    cache: &mut MutexGuard<'_, CacheManager>,
    connection: &RpcInstance,
) -> Result<Mint> {
    let cache_key = format!("common:mint:{mint}:object");
    let ttl = None;
    let mint_data = cache
        .get_or_set_basic(&cache_key, ttl, || async {
            let mint_data = connection.get_account_data(mint).await?;
            Ok(mint_data)
        })
        .await?;
    let mint_acct = unpack_mint_any_size(&mint_data)?;
    Ok(mint_acct)
}
