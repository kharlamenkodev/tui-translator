<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/assets/lockups/tran-logo-dark-1074.png">
    <img alt="tran — a fast, zero-config English ⇄ Russian terminal translator" src="docs/brand/assets/lockups/tran-logo-light-1074.png" width="420">
  </picture>
</p>

[![CI](https://github.com/kharlamenkodev/tui-translator/actions/workflows/ci.yml/badge.svg)](https://github.com/kharlamenkodev/tui-translator/actions/workflows/ci.yml)

A fast, zero-config English ↔ Russian terminal translator. `tran` runs both as a
one-shot command and as a lightweight interactive REPL, using free, keyless online
backends behind a swappable `Translator` trait so offline backends can be added later.

> **Status:** v0.1 — all seven tickets complete (one-shot + REPL + fallback chain +
> polished rendering + direction toggle + copy + stdin/release build).

## Installation

**One-liner (Linux & macOS):**

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/tui-translator/main/install.sh | bash
```

Downloads the latest prebuilt binary for your OS/architecture (Linux x86_64 static;
macOS Apple Silicon), verifies its SHA-256 against the published `SHA256SUMS`, and
installs it to `~/.local/bin` (override with `TRAN_INSTALL_DIR=/custom/path`). No Rust
toolchain required.

**From source (any platform with Rust 1.94+):**

```sh
cargo install --git https://github.com/kharlamenkodev/tui-translator
```

This installs the `tran` binary into `~/.cargo/bin`.

**Prebuilt static binary (Linux x86_64, no Rust required at runtime):**

```sh
git clone https://github.com/kharlamenkodev/tui-translator && cd tui-translator
mise install --locked
rustup target add x86_64-unknown-linux-musl
mise run build:release
install -m 755 target/x86_64-unknown-linux-musl/release/tran ~/.local/bin/tran
```

The result is a single static binary with no runtime dependencies (`ldd` reports
"not a dynamic executable"). Inside an existing checkout, `mise run install` builds
and installs via `cargo install --path .`.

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

## Releasing

Cut a release by pushing a version tag; the `release` workflow builds the static
binary and attaches it to the GitHub Release that `install.sh` downloads:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

## Brand

Logo, wordmark, and color tokens live in [docs/brand](docs/brand) — see the
[brand guide](docs/brand/README.md) for usage and variant selection.

## License

[MIT](LICENSE)
