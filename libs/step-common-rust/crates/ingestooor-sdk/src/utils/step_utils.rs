use regex::Regex;

#[derive(Debug, Default)]
pub struct StepUtils {
    pub ipfs_url: Option<String>,
    pub json_metadata_http_client: reqwest::Client,
}

impl StepUtils {
    pub fn new(ipfs_url: Option<String>) -> Self {
        let json_metadata_http_client = reqwest::Client::new();
        StepUtils {
            ipfs_url,
            json_metadata_http_client,
        }
    }

    pub fn transform_ipfs_url(&self, metadata_uri: &String) -> Option<String> {
        let ipfs_gateway = self.ipfs_url.as_ref()?;
        if ipfs_gateway.is_empty() {
            return None;
        }
        let transformed = if metadata_uri.starts_with("https://nftstorage.link/") {
            metadata_uri.replace("https://nftstorage.link/", ipfs_gateway)
        } else if metadata_uri.starts_with("https://gateway.pinata.cloud/") {
            metadata_uri.replace("https://gateway.pinata.cloud/", ipfs_gateway)
        } else if metadata_uri.starts_with("https://nft-art-generator.mypinata.cloud/") {
            metadata_uri.replace("https://nft-art-generator.mypinata.cloud/", ipfs_gateway)
        } else if metadata_uri.starts_with("https://cloudflare-ipfs.com/") {
            metadata_uri.replace("https://cloudflare-ipfs.com/", ipfs_gateway)
        } else if let Some(index) = metadata_uri.find("/ipfs/") {
            format!("{}{}", ipfs_gateway, &metadata_uri[index + 1..])
        } else if let Some(cid) = Regex::new(r"https?://([\d\w]+)\.ipfs\.nftstorage\.link")
            .ok()?
            .captures(metadata_uri)
            .and_then(|caps| caps.get(1).map(|m| m.as_str().to_string()))
        {
            format!("{}/ipfs/{}", ipfs_gateway, cid)
        } else if metadata_uri.starts_with("https://ftx.us/api/nft/spl_metadata") {
            log::debug!("FTX.us not supported");
            return None;
        } else {
            return None;
        };

        log::debug!("Transformed metadata uri {metadata_uri} to {transformed}");
        Some(transformed)
    }
}
