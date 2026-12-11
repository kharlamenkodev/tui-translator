//! `tran` binary entry point (one-shot and interactive REPL modes).

use std::io::IsTerminal;
use std::time::Instant;

use tui_translator::config::{BackendConfig, build_backend};
use tui_translator::model::DynTranslator;
use tui_translator::{lang, render, repl};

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
    let started = Instant::now();
    let result = backend.translate(text, dir.from, dir.to).await;
    let latency = started.elapsed();
    match result {
        Ok(t) => {
            let output = if std::io::stdout().is_terminal() {
                render::render_colored(text, &t, dir, Some(latency))
            } else {
                render::render_plain(&t)
            };
            println!("{output}");
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
