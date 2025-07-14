use borsh::{BorshDeserialize, BorshSerialize};
use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;

use crate::utils::step_account_reader::StepAccountReader;

pub const TOKEN_EXTENSIONS_TYPE_LEN: usize = 2;
pub const TOKEN_EXTENSIONS_LENGTH_LEN: usize = 2;

pub struct MetadataExtensionData {
    pub pointer_address: Option<Pubkey>,
    pub metadata: Option<MetadataExtensionFields>,
}

pub struct MetadataExtensionFields {
    pub name: String,
    pub symbol: String,
    pub uri: String,
}

/// All fields are optional here since anyone can upload anything as metadata,
/// and it may or may not conform to the standard.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct TokenJSONMetadata {
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
}

impl TokenJSONMetadata {
    pub fn as_trimmed(self) -> Self {
        TokenJSONMetadata {
            name: self.name.as_ref().map(|s| trim_padding_bytes(s)),
            symbol: self.symbol.as_ref().map(|s| trim_padding_bytes(s)),
            description: self.description.as_ref().map(|s| trim_padding_bytes(s)),
            image: self.image.as_ref().map(|s| trim_padding_bytes(s)),
        }
    }
}

#[inline]
pub fn trim_padding_bytes(string: &str) -> String {
    string.replace('\0', "")
}

/// Ripped from the following
///
/// - https://github.com/solana-program/token-2022/blob/main/clients/js-legacy/src/extensions/metadataPointer/state.ts
/// - https://github.com/solana-program/token-metadata/blob/main/clients/js-legacy/src/state.ts
/// - https://github.com/solana-program/token-2022/blob/main/clients/js-legacy/src/extensions/extensionType.ts
/// - https://github.com/solana-program/token-2022/blob/main/clients/js-legacy/src/extensions/extensionType.ts#L280
#[inline]
pub fn get_metadata_extension_data_from_tlv(data: &[u8]) -> Option<MetadataExtensionData> {
    let mut reader = StepAccountReader::new(data);
    let mut data = MetadataExtensionData {
        pointer_address: None,
        metadata: None,
    };
    let mut last_read_index = 0;
    loop {
        if data.metadata.is_some() {
            return Some(data);
        } else if data.pointer_address.is_some() && last_read_index >= 19 {
            return Some(data);
        }

        let entry_type = reader.read_next_le_u16().ok()?;
        let entry_length = reader.read_next_le_u16().ok()? as usize;
        let end_ix = reader.current_index() + entry_length;
        if entry_type == 18 {
            // Skip over authority
            reader.advance_unclamped(32);
            let pointer_addr = reader.read_next_pubkey().ok()?;
            data.pointer_address.replace(*pointer_addr);
        } else if entry_type == 19 {
            // Skip over authority
            reader.advance_unclamped(32);
            // Skip over mint
            reader.advance_unclamped(32);
            let name = read_next_t22_metadata_string_field(&mut reader)?;
            let symbol = read_next_t22_metadata_string_field(&mut reader)?;
            let uri = read_next_t22_metadata_string_field(&mut reader)?;
            let fields = MetadataExtensionFields { name, symbol, uri };
            data.metadata.replace(fields);
            // Not useful now, but could be later, so just leave the advance here.
        }
        last_read_index = entry_type;
        reader.move_index_to(end_ix);
    }
}

fn read_next_t22_metadata_string_field(reader: &mut StepAccountReader) -> Option<String> {
    // Sizes of strings in token22 metadata is a u32, different than borsh
    let len = reader.read_next_le_u32().ok()?;
    let bytes = reader.read_next_bytes(len as usize).ok()?;
    return String::from_utf8(bytes.to_vec()).ok();
}
