//! Backend selection and construction.

use std::sync::Arc;

use crate::backends::google::Google;
use crate::model::DynTranslator;

/// Configuration selecting which translation backend to construct.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(tag = "backend", rename_all = "kebab-case")]
pub enum BackendConfig {
    /// The free, keyless Google Translate endpoint.
    Google,
}

/// Builds the configured translation backend behind the shared trait object.
pub fn build_backend(cfg: BackendConfig, http: reqwest::Client) -> DynTranslator {
    match cfg {
        BackendConfig::Google => Arc::new(Google::new(http)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Translator;

    #[test]
    fn builds_a_google_backend() {
        let backend = build_backend(BackendConfig::Google, reqwest::Client::new());
        assert_eq!(Translator::name(&*backend), "Google");
    }
}
