//! Backend selection and construction.

use std::sync::Arc;

use crate::backends::chain::FallbackChain;
use crate::backends::google::Google;
use crate::backends::mymemory::MyMemory;
use crate::model::DynTranslator;

/// Configuration selecting which translation backend to construct.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "backend", rename_all = "kebab-case")]
pub enum BackendConfig {
    /// Free Google primary with MyMemory fallback.
    Google,
}

/// Builds the configured translation backend behind the shared trait object.
///
/// The `TRAN_GOOGLE_ENDPOINT` and `TRAN_MYMEMORY_ENDPOINT` environment
/// variables override the default endpoints (used by CLI integration tests).
pub fn build_backend(cfg: BackendConfig, http: reqwest::Client) -> DynTranslator {
    match cfg {
        BackendConfig::Google => {
            let google = match endpoint_override("TRAN_GOOGLE_ENDPOINT") {
                Some(url) => Google::with_base_url(http.clone(), url),
                None => Google::new(http.clone()),
            };
            let mymemory = match endpoint_override("TRAN_MYMEMORY_ENDPOINT") {
                Some(url) => MyMemory::with_base_url(http.clone(), url, None),
                None => MyMemory::new(http.clone(), None),
            };
            Arc::new(FallbackChain::new(vec![
                Arc::new(google),
                Arc::new(mymemory),
            ]))
        }
    }
}

fn endpoint_override(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|url| !url.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Translator;

    #[test]
    fn builds_the_google_and_mymemory_fallback_chain() {
        let backend = build_backend(BackendConfig::Google, reqwest::Client::new());
        assert_eq!(Translator::name(&*backend), "auto");
    }
}
