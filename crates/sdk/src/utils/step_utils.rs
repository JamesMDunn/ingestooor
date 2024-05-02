use regex::Regex;

pub struct StepUtils {
    pub ipfs_url: Option<String>,
}

impl StepUtils {
    pub fn new(ipfs_url: Option<String>) -> Self {
        StepUtils { ipfs_url }
    }

    pub fn transform_ipfs_url(&self, mut metadata_uri: String) -> String {
        if let Some(ref ipfs_gateway) = self.ipfs_url {
            if ipfs_gateway.is_empty() {
                return metadata_uri;
            }
            if metadata_uri.starts_with("https://nftstorage.link/") {
                metadata_uri = metadata_uri.replace("https://nftstorage.link/", ipfs_gateway);
            } else if metadata_uri.starts_with("https://gateway.pinata.cloud/") {
                metadata_uri = metadata_uri.replace("https://gateway.pinata.cloud/", ipfs_gateway);
            } else if metadata_uri.starts_with("https://nft-art-generator.mypinata.cloud/") {
                metadata_uri =
                    metadata_uri.replace("https://nft-art-generator.mypinata.cloud/", ipfs_gateway);
            } else if metadata_uri.starts_with("https://cloudflare-ipfs.com/") {
                metadata_uri = metadata_uri.replace("https://cloudflare-ipfs.com/", ipfs_gateway);
            } else if metadata_uri.contains("/ipfs/") {
                if let Some(index) = metadata_uri.find("/ipfs/") {
                    metadata_uri = format!("{}{}", ipfs_gateway, &metadata_uri[index..]);
                }
            } else if metadata_uri.contains(".ipfs.nftstorage.link") {
                let re = Regex::new(r"https?://([\d\w]+)\.ipfs\.nftstorage\.link").unwrap();
                let cid = re
                    .captures(metadata_uri.as_str())
                    .map(|caps| caps[1].to_string());
                if let Some(cid) = cid {
                    metadata_uri = format!("{}/ipfs/{}", ipfs_gateway, cid)
                }
            } else if metadata_uri.starts_with("https://ftx.us/api/nft/spl_metadata") {
                log::info!("FTX.us not supported");
            }
        }
        metadata_uri
    }
}
