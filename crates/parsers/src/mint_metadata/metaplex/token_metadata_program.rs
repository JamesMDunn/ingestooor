use std::{collections::HashSet, sync::Arc};

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use borsh::{BorshDeserialize, BorshSerialize};

use log::warn;
use mpl_token_metadata::{accounts::Metadata, types::TokenStandard};

use step_ingestooor_sdk::{
    rpc::RpcInstance,
    schema::{MintMetadataSchema, Schema},
    trait_defs::{cache::CacheLike, transaction::TransactionLike},
    utils::util_fns::get_partially_decoded_variant,
};
use tokio::sync::Mutex;

use crate::{TransactionParserFilter, TransactionParserTrait};

pub struct MetaplexTokenMetadata;

const MPL_TOKEN_METADATA_PROGRAM: &str = "metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s";

#[async_trait]
impl TransactionParserTrait for MetaplexTokenMetadata {
    fn get_name(&self) -> &'static str {
        "Metaplex Token Metadata"
    }

    fn get_filters(&self) -> Vec<TransactionParserFilter> {
        vec![TransactionParserFilter::ProgramId(
            MPL_TOKEN_METADATA_PROGRAM.to_string(),
        )]
    }

    async fn invoke(
        &self,
        txn: &impl TransactionLike,
        schema: &mut Vec<Schema>,
        _cache: Arc<Mutex<impl CacheLike>>,
        _connection: RpcInstance,
    ) -> Result<()> {
        // What ixs are we looking for?
        // LEGACY IXS
        // CreateMetadataAccountV3
        // UpdateMetadataAccountV2
        // SetTokenStandard
        // CreateMasterEditionV3 (Sets token standard)
        // MintNewEditionFromMasterEditionViaToken (Called by Print, make new edition and set metadata to match parent)
        // BurnNft (metadata becomes null... should we handle and remove from DB?)
        // BurnEditionNft (same as above, but for editions... should we handle and remove from DB?)

        // NEW IXS
        // Burn (metadata becomes null... should we handle and remove from DB?)
        // Create
        // Update
        // Print

        let metadata_addresses = txn
            .get_flattened_ixs()
            .filter_map(|ix| {
                let part_deco = get_partially_decoded_variant(ix.instruction)?;

                if part_deco.program_id != MPL_TOKEN_METADATA_PROGRAM {
                    return None;
                }

                let ix_discrim = bs58::decode(&part_deco.data).into_vec().ok()?[0];

                let address = match ix_discrim {
                    11 | 14 | 15 | 29 | 33 | 35 | 37 | 42 | 55 => {
                        // MintNewEditionFromMasterEditionViaToken
                        // PuffMetadata
                        // UpdateMetadataAccountV2
                        // BurnNft
                        // CreateMetadataAccountV3
                        // SetTokenStandard
                        // BurnEditionNft
                        // Create
                        // Print
                        part_deco.accounts.get(0)
                    }
                    17 => {
                        // CreateMasterEditionV3
                        part_deco.accounts.get(5)
                    }
                    41 => {
                        // Burn (New as of April 2024)
                        part_deco.accounts.get(2)
                    }
                    50 => {
                        // Update
                        part_deco.accounts.get(4)
                    }
                    _ => return None,
                };

                address
            })
            .collect::<HashSet<_>>(); // Dedupe

        for address in metadata_addresses {
            let pre_data = txn
                .get_account_data_before(&address)?
                .map(|d| Metadata::from_bytes(&d));
            let post_data = txn
                .get_account_data_after(&address)?
                .map(|d| Metadata::from_bytes(&d));

            let mint: String;
            let name: Option<String>;
            let symbol: Option<String>;
            // let uri: Option<String>;
            let token_standard: Option<i16>;

            let logouri = None;
            let description = None;

            match (pre_data, post_data) {
                (Some(Ok(pre)), Some(Ok(post))) => {
                    mint = post.mint.to_string();
                    // Both accounts exist, so we can compare them
                    if pre.name != post.name {
                        name = Some(Self::trim_padding_bytes(post.name));
                    } else {
                        name = None;
                    }

                    if pre.symbol != post.symbol {
                        symbol = Some(Self::trim_padding_bytes(post.symbol));
                    } else {
                        symbol = None;
                    }

                    // if pre.uri != post.uri {
                    //     uri = Some(post.uri);
                    // } else {
                    //     uri = None;
                    // }

                    if pre.token_standard != post.token_standard {
                        token_standard = post.token_standard.map(Self::token_standard_to_i16);
                    } else {
                        token_standard = None;
                    }
                }
                (None, Some(Ok(post))) => {
                    mint = post.mint.to_string();
                    // Account was created, add all data to DB
                    name = Some(Self::trim_padding_bytes(post.name));
                    symbol = Some(Self::trim_padding_bytes(post.symbol));
                    // uri = Some(post.uri);
                    token_standard = post.token_standard.map(Self::token_standard_to_i16);
                }
                (_, None) => {
                    // Burned or closed. We should remove this from the DB?
                    continue;
                }
                (Some(Err(e_pre)), _) => {
                    return Err(anyhow!("Error deserializing pre-data: {:?}", e_pre));
                }
                (_, Some(Err(e_post))) => {
                    return Err(anyhow!("Error deserializing post-data: {:?}", e_post));
                }
            }

            if mint == "So11111111111111111111111111111111111111112".to_string() {
              warn!("Found wrapped sol being used here WTF??? {}", txn.get_signature());
            }

            let row = Schema::MintMetadata(MintMetadataSchema {
                mint,
                name,
                symbol,
                description,
                logouri,
                token_standard,
            });

            warn!("{:?}", row);

            schema.push(row);
        }

        Ok(())
    }
}

impl MetaplexTokenMetadata {
    pub fn token_standard_to_i16(standard: TokenStandard) -> i16 {
        let mut buf: Vec<u8> = vec![];
        standard.serialize(&mut buf).unwrap();
        i16::from_le_bytes([buf[0], 0])
    }

    pub fn trim_padding_bytes(string: String) -> String {
        string.trim_end_matches(char::from(0)).to_string()
    }
}
