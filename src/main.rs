//! `tran` binary entry point (one-shot and interactive REPL modes).

use tui_translator::config::{BackendConfig, build_backend};
use tui_translator::model::DynTranslator;
use tui_translator::{lang, repl};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let backend = build_backend(BackendConfig::Google, reqwest::Client::new());
    match std::env::args().nth(1) {
        Some(text) => one_shot(backend, &text).await,
        None => {
            if let Err(err) = repl::run(backend).await {
                eprintln!("usage: tran <text> ({err})");
                std::process::exit(2);
            }
            Ok(())
        }
    }
}

async fn one_shot(backend: DynTranslator, text: &str) -> anyhow::Result<()> {
    let dir = lang::default_direction(text);
    match backend.translate(text, dir.from, dir.to).await {
        Ok(t) => println!("{}", t.primary),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
