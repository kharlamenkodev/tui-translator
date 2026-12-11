//! Core translation types and the swappable backend seam.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use crate::lang::Lang;

/// A completed translation: primary text, alternatives, and the serving backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    /// The best (first) translation.
    pub primary: String,
    /// Additional candidate translations.
    pub alternatives: Vec<String>,
    /// The backend that produced this translation (drives the status line).
    pub served_by: &'static str,
}

/// Errors produced while translating text.
#[derive(Debug, thiserror::Error)]
pub enum TranslateError {
    /// Transport-level HTTP failure.
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
    /// The backend throttled the request.
    #[error("rate limited (retry after {retry_after:?})")]
    RateLimited {
        /// Server-provided `Retry-After` delay, when present.
        retry_after: Option<Duration>,
    },
    /// The backend's quota was exhausted.
    #[error("quota exceeded")]
    Quota,
    /// Credentials are missing or rejected.
    #[error("authentication failed or missing key")]
    Auth,
    /// The requested language pair is unsupported.
    #[error("language pair not supported: {from:?} -> {to:?}")]
    UnsupportedLanguage {
        /// Source language.
        from: Lang,
        /// Target language.
        to: Lang,
    },
    /// The input text was empty or whitespace-only.
    #[error("empty input")]
    EmptyInput,
    /// An unexpected backend or response error.
    #[error("backend error: {0}")]
    Other(String),
}

/// An asynchronous, swappable translation backend.
#[async_trait]
pub trait Translator: Send + Sync {
    /// Display name of the backend (e.g. `"Google"`).
    fn name(&self) -> &'static str;

    /// Translates `text` from `from` into `to`.
    async fn translate(
        &self,
        text: &str,
        from: Lang,
        to: Lang,
    ) -> Result<Translation, TranslateError>;
}

/// Shared, type-erased translation backend.
pub type DynTranslator = Arc<dyn Translator>;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::lang::default_direction;

    #[derive(Default)]
    struct FakeTranslator {
        calls: Mutex<Vec<(Lang, Lang)>>,
    }

    impl FakeTranslator {
        fn calls(&self) -> Vec<(Lang, Lang)> {
            self.calls
                .lock()
                .expect("calls lock is not poisoned")
                .clone()
        }
    }

    #[async_trait]
    impl Translator for FakeTranslator {
        fn name(&self) -> &'static str {
            "Fake"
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
            self.calls
                .lock()
                .expect("calls lock is not poisoned")
                .push((from, to));
            Ok(Translation {
                primary: text.to_string(),
                alternatives: Vec::new(),
                served_by: self.name(),
            })
        }
    }

    async fn translate_via_fake(
        backend: Arc<FakeTranslator>,
        text: &str,
    ) -> Result<Translation, TranslateError> {
        let dir = default_direction(text);
        backend.translate(text, dir.from, dir.to).await
    }

    #[tokio::test]
    async fn routes_english_input_toward_russian() {
        let backend = Arc::new(FakeTranslator::default());
        let result = translate_via_fake(Arc::clone(&backend), "Hello").await;
        assert_eq!(
            (result.is_ok(), backend.calls()),
            (true, vec![(Lang::En, Lang::Ru)])
        );
    }

    #[tokio::test]
    async fn routes_russian_input_toward_english() {
        let backend = Arc::new(FakeTranslator::default());
        let result = translate_via_fake(Arc::clone(&backend), "Привет").await;
        assert_eq!(
            (result.is_ok(), backend.calls()),
            (true, vec![(Lang::Ru, Lang::En)])
        );
    }

    #[tokio::test]
    async fn returns_empty_input_without_calling_the_backend() {
        let backend = Arc::new(FakeTranslator::default());
        let result = translate_via_fake(Arc::clone(&backend), "  ").await;
        assert!(matches!(result, Err(TranslateError::EmptyInput)) && backend.calls().is_empty());
    }
}
