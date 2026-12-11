//! Keyless MyMemory translation API backend (secondary fallback).

use async_trait::async_trait;

use crate::lang::Lang;
use crate::model::{TranslateError, Translation, Translator, ensure_success};

/// Default endpoint documented at <https://mymemory.translated.net/doc/spec.php>.
const DEFAULT_BASE_URL: &str = "https://api.mymemory.translated.net/get";

/// Client for the MyMemory `get` API (5,000 chars/day anonymous quota).
pub struct MyMemory {
    http: reqwest::Client,
    base_url: String,
    email: Option<String>,
}

impl MyMemory {
    /// Creates a backend targeting the live MyMemory endpoint.
    pub fn new(http: reqwest::Client, email: Option<String>) -> Self {
        Self {
            http,
            base_url: DEFAULT_BASE_URL.into(),
            email,
        }
    }

    /// Test seam: point the backend at a mock HTTP server.
    pub fn with_base_url(http: reqwest::Client, base_url: String, email: Option<String>) -> Self {
        Self {
            http,
            base_url,
            email,
        }
    }
}

#[async_trait]
impl Translator for MyMemory {
    fn name(&self) -> &'static str {
        "MyMemory"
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
        let langpair = format!("{}|{}", from.code(), to.code());
        let mut query = vec![("q", text), ("langpair", langpair.as_str()), ("mt", "1")];
        if let Some(email) = self.email.as_deref() {
            query.push(("de", email));
        }
        let resp = self.http.get(&self.base_url).query(&query).send().await?;
        ensure_success(&resp)?;
        parse_mymemory(&resp.json::<serde_json::Value>().await?)
    }
}

fn response_status(j: &serde_json::Value) -> Option<u16> {
    j["responseStatus"]
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .or_else(|| j["responseStatus"].as_str().and_then(|s| s.parse().ok()))
}

fn parse_mymemory(j: &serde_json::Value) -> Result<Translation, TranslateError> {
    match response_status(j) {
        Some(200) => j["responseData"]["translatedText"]
            .as_str()
            .map(|primary| Translation {
                primary: primary.to_string(),
                alternatives: Vec::new(),
                served_by: "MyMemory",
            })
            .ok_or_else(|| TranslateError::Other("unexpected MyMemory response shape".into())),
        status => {
            if j["quotaFinished"].as_bool() == Some(true) {
                return Err(TranslateError::Quota);
            }
            if status == Some(429) {
                return Err(TranslateError::RateLimited { retry_after: None });
            }
            let details = j["responseDetails"].as_str().unwrap_or("unknown error");
            if details.to_ascii_uppercase().contains("QUOTA") {
                Err(TranslateError::Quota)
            } else {
                Err(TranslateError::Other(format!(
                    "MyMemory status {}: {details}",
                    status.map_or_else(|| "unknown".to_owned(), |s| s.to_string())
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_the_translated_text() {
        let payload = json!({
            "responseStatus": "200",
            "responseData": { "translatedText": "Привет" }
        });
        let result = parse_mymemory(&payload).expect("valid MyMemory payload parses");
        assert_eq!(
            result,
            Translation {
                primary: "Привет".into(),
                alternatives: Vec::new(),
                served_by: "MyMemory"
            }
        );
    }

    #[test]
    fn parses_a_numeric_200_response_status() {
        let payload = json!({
            "responseStatus": 200,
            "responseData": { "translatedText": "Привет" }
        });
        let result = parse_mymemory(&payload);
        assert_eq!(result.ok().map(|t| t.primary), Some("Привет".into()));
    }

    #[test]
    fn maps_a_non_200_response_status_to_quota() {
        let payload = json!({
            "responseStatus": 403,
            "responseDetails": "QUOTA EXCEEDED"
        });
        let result = parse_mymemory(&payload);
        assert!(matches!(result, Err(TranslateError::Quota)));
    }

    #[test]
    fn maps_quota_finished_to_quota() {
        let payload = json!({
            "responseStatus": 429,
            "responseDetails": "MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS FOR TODAY",
            "quotaFinished": true
        });
        let result = parse_mymemory(&payload);
        assert!(matches!(result, Err(TranslateError::Quota)));
    }

    #[test]
    fn maps_a_429_body_without_quota_finished_to_rate_limited() {
        let payload = json!({
            "responseStatus": 429,
            "responseDetails": "TOO MANY REQUESTS"
        });
        let result = parse_mymemory(&payload);
        assert!(matches!(result, Err(TranslateError::RateLimited { .. })));
    }

    #[test]
    fn includes_response_details_for_other_body_failures() {
        let payload = json!({
            "responseStatus": 400,
            "responseDetails": "QUERY LENGTH LIMIT EXCEEDED"
        });
        let result = parse_mymemory(&payload);
        assert!(
            matches!(result, Err(TranslateError::Other(msg)) if msg.contains("400") && msg.contains("QUERY LENGTH LIMIT"))
        );
    }

    #[tokio::test]
    async fn rejects_empty_input_without_a_network_call() {
        let backend =
            MyMemory::with_base_url(reqwest::Client::new(), "http://127.0.0.1:9".into(), None);
        let result = backend.translate("   ", Lang::En, Lang::Ru).await;
        assert!(matches!(result, Err(TranslateError::EmptyInput)));
    }
}
