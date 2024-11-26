use regex::Regex;
use reqwest::Url;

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
        let cid = if let Some(index) = metadata_uri.find("/ipfs/") {
            metadata_uri[index + 6..].to_string()
        } else if let Some(cid) = Regex::new(r"https?://([\d\w]+)\.ipfs\.nftstorage\.link")
            .ok()?
            .captures(metadata_uri)
            .and_then(|caps| caps.get(1).map(|m| m.as_str().to_string()))
        {
            cid
        } else {
            return None;
        };

        let transformed = if ipfs_gateway.contains("{}") {
            // Replace placeholder `{}` with the CID
            ipfs_gateway.replace("{}", &cid)
        } else {
            // Append `/ipfs/<CID>` to the base IPFS gateway
            format!("{}/ipfs/{}", ipfs_gateway.trim_end_matches('/'), cid)
        };

        if log::log_enabled!(log::Level::Debug) {
            // Parse the transformed URL and trim query parameters
            let parsed_url = Url::parse(&transformed).ok()?;
            let trimmed_url = parsed_url.join("").ok()?.to_string();

            log::debug!(
                "Transformed metadata uri {} to {}",
                metadata_uri,
                trimmed_url
            );
        }
        Some(transformed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::rc::Rc;

    #[test]
    fn test_ipfs_url() {
        let ipfs_url = "https://custom.gateway";
        env::set_var("IPFS_URL", ipfs_url);

        let ipfs_env_url = env::var("IPFS_URL").ok();
        let step_utils = Rc::new(StepUtils::new(ipfs_env_url));

        let uri = "https://example.com/ipfs/QmTestCid123";

        let transformed_uri = step_utils.transform_ipfs_url(&uri.to_string());

        assert_eq!(
            transformed_uri,
            Some("https://custom.gateway/ipfs/QmTestCid123".to_string()),
            "The transformed URI should use the custom gateway with the CID"
        );
    }

    #[test]
    fn test_ipfs_url_with_storage_link() {
        let ipfs_url = "https://custom.gateway";
        env::set_var("IPFS_URL", ipfs_url);

        let ipfs_env_url = env::var("IPFS_URL").ok();
        let step_utils = Rc::new(StepUtils::new(ipfs_env_url));

        let uri = "https://QmTestCid123.ipfs.nftstorage.link";

        let transformed_uri = step_utils.transform_ipfs_url(&uri.to_string());

        assert_eq!(
            transformed_uri,
            Some("https://custom.gateway/ipfs/QmTestCid123".to_string()),
            "The transformed URI should use the custom gateway with the CID from storage link"
        );
    }

    #[test]
    fn test_ipfs_url_with_placeholder_in_gateway() {
        let ipfs_url = "https://custom.gateway/ipfs/{}?arg=1";
        env::set_var("IPFS_URL", ipfs_url);

        let ipfs_env_url = env::var("IPFS_URL").ok();
        let step_utils = Rc::new(StepUtils::new(ipfs_env_url));

        let uri = "https://example.com/ipfs/QmTestCid123";

        let transformed_uri = step_utils.transform_ipfs_url(&uri.to_string());

        assert_eq!(
            transformed_uri,
            Some("https://custom.gateway/ipfs/QmTestCid123?arg=1".to_string()),
            "The transformed URI should replace the placeholder with the CID"
        );
    }
}
