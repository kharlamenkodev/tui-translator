//! `tran` binary entry point (one-shot and interactive REPL modes).

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let Some(text) = std::env::args().nth(1) else {
        eprintln!("usage: tran <text>"); // ticket 04 replaces this with the REPL
        std::process::exit(2);
    };
    let dir = tui_translator::lang::default_direction(&text);
    let backend = tui_translator::config::build_backend(
        tui_translator::config::BackendConfig::Google,
        reqwest::Client::new(),
    );
    match backend.translate(&text, dir.from, dir.to).await {
        Ok(t) => println!("{}", t.primary),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}
