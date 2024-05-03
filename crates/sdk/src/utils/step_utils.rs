use regex::Regex;

pub struct StepUtils {
    pub ipfs_url: Option<String>,
}

impl StepUtils {
    pub fn new(ipfs_url: Option<String>) -> Self {
        StepUtils { ipfs_url }
    }

    pub fn transform_ipfs_url(&self, metadata_uri: &String) -> String {
        let mut transformed = metadata_uri.clone();
        let Some(ref ipfs_gateway) = self.ipfs_url else {
            return transformed;
        };
        if ipfs_gateway.is_empty() {
            return transformed;
        }
        if metadata_uri.starts_with("https://nftstorage.link/") {
            transformed = metadata_uri.replace("https://nftstorage.link/", ipfs_gateway);
        } else if metadata_uri.starts_with("https://gateway.pinata.cloud/") {
            transformed = metadata_uri.replace("https://gateway.pinata.cloud/", ipfs_gateway);
        } else if metadata_uri.starts_with("https://nft-art-generator.mypinata.cloud/") {
            transformed =
                metadata_uri.replace("https://nft-art-generator.mypinata.cloud/", ipfs_gateway);
        } else if metadata_uri.starts_with("https://cloudflare-ipfs.com/") {
            transformed = metadata_uri.replace("https://cloudflare-ipfs.com/", ipfs_gateway);
        } else if metadata_uri.contains("/ipfs/") {
            if let Some(index) = metadata_uri.find("/ipfs/") {
                transformed = format!("{}{}", ipfs_gateway, &metadata_uri[index..]);
            }
        } else if metadata_uri.contains(".ipfs.nftstorage.link") {
            let re = Regex::new(r"https?://([\d\w]+)\.ipfs\.nftstorage\.link").unwrap();
            let cid = re
                .captures(metadata_uri.as_str())
                .map(|caps| caps[1].to_string());
            if let Some(cid) = cid {
                transformed = format!("{}/ipfs/{}", ipfs_gateway, cid)
            }
        } else if metadata_uri.starts_with("https://ftx.us/api/nft/spl_metadata") {
            log::debug!("FTX.us not supported");
        }
        log::debug!("Transformed metadata uri {metadata_uri} to {transformed}");
        transformed
    }
}
