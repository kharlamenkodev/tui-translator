//! Ordered fallback chain that tries multiple backends until one succeeds.

use async_trait::async_trait;

use crate::lang::Lang;
use crate::model::{DynTranslator, TranslateError, Translation, Translator};

/// Tries each configured backend in order and returns the first success.
pub struct FallbackChain {
    backends: Vec<DynTranslator>,
}

impl FallbackChain {
    /// Creates a chain that tries `backends` in order.
    pub fn new(backends: Vec<DynTranslator>) -> Self {
        Self { backends }
    }
}

#[async_trait]
impl Translator for FallbackChain {
    fn name(&self) -> &'static str {
        "auto"
    }

    async fn translate(
        &self,
        text: &str,
        from: Lang,
        to: Lang,
    ) -> Result<Translation, TranslateError> {
        let mut last = None;
        for backend in &self.backends {
            match backend.translate(text, from, to).await {
                Ok(t) => return Ok(t),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| TranslateError::Other("no backends configured".into())))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct FakeBackend {
        name: &'static str,
        primary: Option<&'static str>,
        calls: Arc<AtomicUsize>,
    }

    impl FakeBackend {
        fn ok(name: &'static str, primary: &'static str) -> Arc<Self> {
            Arc::new(Self {
                name,
                primary: Some(primary),
                calls: Arc::new(AtomicUsize::new(0)),
            })
        }

        fn failing(name: &'static str) -> Arc<Self> {
            Arc::new(Self {
                name,
                primary: None,
                calls: Arc::new(AtomicUsize::new(0)),
            })
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::Relaxed)
        }
    }

    #[async_trait]
    impl Translator for FakeBackend {
        fn name(&self) -> &'static str {
            self.name
        }

        async fn translate(
            &self,
            _text: &str,
            _from: Lang,
            _to: Lang,
        ) -> Result<Translation, TranslateError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            match self.primary {
                Some(primary) => Ok(Translation {
                    primary: primary.into(),
                    alternatives: Vec::new(),
                    served_by: self.name,
                }),
                None => Err(TranslateError::Other(format!("{} failed", self.name))),
            }
        }
    }

    #[tokio::test]
    async fn returns_the_first_successful_backend() {
        let primary = FakeBackend::ok("Google", "Привет");
        let fallback = FakeBackend::ok("MyMemory", "Здравствуйте");
        let chain = FallbackChain::new(vec![
            Arc::clone(&primary) as DynTranslator,
            fallback.clone(),
        ]);
        let result = chain.translate("Hello", Lang::En, Lang::Ru).await;
        assert_eq!(
            (
                result.ok().map(|t| t.primary),
                primary.calls(),
                fallback.calls()
            ),
            (Some("Привет".into()), 1, 0)
        );
    }

    #[tokio::test]
    async fn falls_back_when_the_primary_fails() {
        let primary = FakeBackend::failing("Google");
        let fallback = FakeBackend::ok("MyMemory", "Привет");
        let chain = FallbackChain::new(vec![
            Arc::clone(&primary) as DynTranslator,
            fallback.clone(),
        ]);
        let result = chain.translate("Hello", Lang::En, Lang::Ru).await;
        assert_eq!(
            (
                result.ok().map(|t| t.primary),
                primary.calls(),
                fallback.calls()
            ),
            (Some("Привет".into()), 1, 1)
        );
    }

    #[tokio::test]
    async fn returns_the_last_error_when_all_fail() {
        let chain = FallbackChain::new(vec![
            FakeBackend::failing("Google"),
            FakeBackend::failing("MyMemory"),
        ]);
        let result = chain.translate("Hello", Lang::En, Lang::Ru).await;
        assert!(matches!(result, Err(TranslateError::Other(msg)) if msg == "MyMemory failed"));
    }

    #[tokio::test]
    async fn reports_an_error_for_an_empty_chain() {
        let chain = FallbackChain::new(Vec::new());
        let result = chain.translate("Hello", Lang::En, Lang::Ru).await;
        assert!(
            matches!(result, Err(TranslateError::Other(msg)) if msg == "no backends configured")
        );
    }

    #[tokio::test]
    async fn stamps_the_serving_backend_name() {
        let chain = FallbackChain::new(vec![
            FakeBackend::failing("Google"),
            FakeBackend::ok("MyMemory", "Привет"),
        ]);
        let result = chain
            .translate("Hello", Lang::En, Lang::Ru)
            .await
            .expect("fallback succeeds");
        assert_eq!(result.served_by, "MyMemory");
    }
}
