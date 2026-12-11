//! `tran` binary entry point (one-shot, piped stdin, and interactive REPL modes).

use std::io::{IsTerminal, read_to_string};
use std::sync::Arc;
use std::time::Instant;

use tui_translator::clipboard::{self, ClipboardFn};
use tui_translator::config::{BackendConfig, build_backend};
use tui_translator::model::DynTranslator;
use tui_translator::{lang, render, repl};

/// Parsed CLI options: `tran [--swap] [--copy] [text]`.
#[derive(Debug, Default, PartialEq, Eq)]
struct CliArgs {
    text: Option<String>,
    swap: bool,
    copy: bool,
}

/// Scans arguments for `--swap` and `--copy`, joining remaining words into text.
fn parse_args(args: impl IntoIterator<Item = String>) -> CliArgs {
    let mut parsed = CliArgs::default();
    let mut words = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--swap" => parsed.swap = true,
            "--copy" => parsed.copy = true,
            _ => words.push(arg),
        }
    }
    if !words.is_empty() {
        parsed.text = Some(words.join(" "));
    }
    parsed
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let backend = build_backend(BackendConfig::Google, reqwest::Client::new());
    let clipboard: ClipboardFn = Arc::new(clipboard::copy);
    let args = parse_args(std::env::args().skip(1));
    if let Some(text) = args.text {
        return one_shot(backend, &text, args.swap, args.copy, false, &clipboard).await;
    }
    if !std::io::stdin().is_terminal() {
        let text = read_to_string(std::io::stdin())?;
        return one_shot(backend, &text, args.swap, args.copy, true, &clipboard).await;
    }
    if let Err(err) = repl::run(backend).await {
        eprintln!("usage: tran [--swap] [--copy] <text> ({err})");
        std::process::exit(2);
    }
    Ok(())
}

async fn one_shot(
    backend: DynTranslator,
    text: &str,
    swap: bool,
    copy: bool,
    plain: bool,
    clipboard: &ClipboardFn,
) -> anyhow::Result<()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(());
    }
    let mut dir = lang::default_direction(text);
    if swap {
        dir = dir.flipped();
    }
    let started = Instant::now();
    let result = backend.translate(text, dir.from, dir.to).await;
    let latency = started.elapsed();
    match result {
        Ok(t) => {
            let output = if !plain && std::io::stdout().is_terminal() {
                render::render_colored(text, &t, dir, Some(latency))
            } else {
                render::render_plain(&t)
            };
            println!("{output}");
            if copy && let Err(err) = clipboard(&t.primary) {
                eprintln!("warning: {err}");
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use tui_translator::clipboard::ClipboardError;
    use tui_translator::lang::Lang;
    use tui_translator::model::{TranslateError, Translation, Translator};

    use super::*;

    struct StubTranslator;

    #[async_trait]
    impl Translator for StubTranslator {
        fn name(&self) -> &'static str {
            "Stub"
        }

        async fn translate(
            &self,
            text: &str,
            _from: Lang,
            _to: Lang,
        ) -> Result<Translation, TranslateError> {
            Ok(Translation {
                primary: format!("translated: {text}"),
                alternatives: Vec::new(),
                served_by: self.name(),
            })
        }
    }

    #[test]
    fn parses_flags_before_or_after_the_text() {
        for args in [
            ["--swap", "--copy", "Hello"].map(str::to_owned),
            ["Hello", "--swap", "--copy"].map(str::to_owned),
        ] {
            assert_eq!(
                parse_args(args),
                CliArgs {
                    text: Some("Hello".to_owned()),
                    swap: true,
                    copy: true,
                }
            );
        }
        assert_eq!(parse_args(Vec::new()), CliArgs::default());
        assert_eq!(
            parse_args(["How".to_owned(), "are".to_owned(), "you?".to_owned()]).text,
            Some("How are you?".to_owned())
        );
    }

    #[tokio::test]
    async fn one_shot_with_copy_succeeds_even_when_clipboard_is_unavailable() {
        let backend: DynTranslator = Arc::new(StubTranslator);
        let clipboard: ClipboardFn =
            Arc::new(|_| Err(ClipboardError::Unavailable("no display".to_owned())));
        let result = one_shot(backend, "Hello", true, true, false, &clipboard).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn one_shot_with_blank_input_skips_translation() {
        let backend: DynTranslator = Arc::new(StubTranslator);
        let clipboard: ClipboardFn =
            Arc::new(|_| Err(ClipboardError::Unavailable("no display".to_owned())));
        let result = one_shot(backend, " \n\t ", false, false, true, &clipboard).await;
        assert!(result.is_ok());
    }
}
