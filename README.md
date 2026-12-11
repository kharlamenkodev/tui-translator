# TUI Translator (`tran`)

A fast, zero-config English ↔ Russian terminal translator. `tran` runs both as a
one-shot command and as a lightweight interactive REPL, using free, keyless online
backends behind a swappable `Translator` trait so offline backends can be added later.

> **Status:** Project scaffold (ticket 01). Translation behavior, REPL, and polished
> rendering arrive in tickets 02–07.

## Prerequisites

- [`mise`](https://mise.jdx.dev/) (2026.11.8 or newer)
- Rust 1.94.0 (pinned in `rust-toolchain.toml` and installed by `mise`)

## Setup and local CI

```sh
mise install --locked
mise run hooks:install
mise run ci
```

`mise run ci` runs the 16-stage local pipeline (preflight, formatting, type-check,
Clippy, docs, workflow/shell/spelling/commit lints, dependency audits, unit,
integration, and doc tests, coverage, and artifact checks) and records per-stage
results in `target/ci/stages.tsv`.

## Running

```sh
cargo run --bin tran -- "Hello"
```
