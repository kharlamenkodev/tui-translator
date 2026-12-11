//! Free, keyless Google Translate web endpoint backend.

use async_trait::async_trait;

use crate::lang::Lang;
use crate::model::{TranslateError, Translation, Translator, ensure_success};

/// Default endpoint used by `translate-shell` and other unofficial clients.
const DEFAULT_BASE_URL: &str = "https://translate.googleapis.com/translate_a/single";

/// Client for Google's undocumented `translate_a/single` endpoint.
pub struct Google {
    http: reqwest::Client,
    base_url: String,
}

impl Google {
    /// Creates a backend targeting the live Google Translate endpoint.
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            base_url: DEFAULT_BASE_URL.into(),
        }
    }

    /// Test seam: point the backend at a mock HTTP server.
    pub fn with_base_url(http: reqwest::Client, base_url: String) -> Self {
        Self { http, base_url }
    }
}

#[async_trait]
impl Translator for Google {
    fn name(&self) -> &'static str {
        "Google"
    }

    async fn translate(
        &self,
        text: &str,
        from: Lang,
        to: Lang,
    ) -> Result<Translation, TranslateError> {
        if text.trim().is_empty() {
            return Err(TranslateError::EmptyInput);
        }
        let resp = self
            .http
            .get(&self.base_url)
            .query(&[
                ("client", "gtx"),
                ("sl", from.code()),
                ("tl", to.code()),
                ("dt", "t"),
                ("q", text),
            ])
            .send()
            .await?;
        ensure_success(&resp)?;
        parse_google(&resp.json::<serde_json::Value>().await?)
    }
}

fn parse_google(j: &serde_json::Value) -> Result<Translation, TranslateError> {
    let mut parts = Vec::new();
    if let Some(rows) = j[0].as_array() {
        for row in rows {
            if let Some(s) = row[0].as_str() {
                parts.push(s.to_string());
            }
        }
    }
    let mut iter = parts.into_iter();
    match iter.next() {
        Some(primary) => Ok(Translation {
            primary,
            alternatives: iter.collect(),
            served_by: "Google",
        }),
        None => Err(TranslateError::Other(
            "unexpected Google response shape".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_the_primary_translation() {
        let response = json!([[["Привет", "Hello", null, null, 1]], null, "en"]);
        let result = parse_google(&response).expect("valid Google payload parses");
        assert_eq!(
            result,
            Translation {
                primary: "Привет".into(),
                alternatives: Vec::new(),
                served_by: "Google"
            }
        );
    }

    #[test]
    fn collects_alternatives_after_the_primary() {
        let response = json!([[["Привет", "Hello"], ["Здравствуйте", "Hello"]]]);
        let result = parse_google(&response).expect("valid Google payload parses");
        assert_eq!(result.alternatives, vec!["Здравствуйте".to_string()]);
    }

    #[test]
    fn errors_on_a_missing_rows_shape() {
        let result = parse_google(&json!([null, null]));
        assert!(matches!(result, Err(TranslateError::Other(_))));
    }

    #[tokio::test]
    async fn rejects_empty_input_without_a_network_call() {
        let backend = Google::with_base_url(reqwest::Client::new(), "http://127.0.0.1:9".into());
        let result = backend.translate("   ", Lang::En, Lang::Ru).await;
        assert!(matches!(result, Err(TranslateError::EmptyInput)));
    }
}
