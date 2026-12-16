<p align="center">
  <picture>
    <source
      media="(prefers-color-scheme: dark)"
      srcset="docs/brand/assets/lockups/tran-logo-dark.svg"
    >
    <img
      alt="tran — Dual Chevron Exchange logo"
      src="docs/brand/assets/lockups/tran-logo-light.svg"
      width="320"
    >
  </picture>
</p>

# tran

**A fast, zero-config English ⇄ Russian terminal translator.**

[![CI](https://github.com/kharlamenkodev/tui-translator/actions/workflows/ci.yml/badge.svg)](https://github.com/kharlamenkodev/tui-translator/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kharlamenkodev/tui-translator)](https://github.com/kharlamenkodev/tui-translator/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-0D1117)](#license)

`tran` translates between English and Russian from the terminal. It runs as a one-shot command
(`tran "Hello"`), reads piped stdin, and opens a lightweight interactive REPL when invoked with no
arguments. Free, keyless online backends sit behind a swappable `Translator` trait, so an offline
backend can be added later without redesigning the UI.

**Contents:** [Installation](#installation) · [Usage](#usage) · [Interactive REPL](#interactive-repl) ·
[How translation works](#how-translation-works) · [Current limitations](#current-limitations) ·
[Future direction](#future-direction) · [Development](#development) · [License](#license)

## Installation

Install a prebuilt static binary for Linux x86_64 or macOS on Apple Silicon, or build `tran` from
source.

### Prebuilt installer

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/tui-translator/main/install.sh | bash
```

Installs `tran` into `~/.local/bin` (override with `TRAN_INSTALL_DIR=/custom/path`). Run the command
again to update. Before installing, the script resolves the latest release, verifies the exact
archive entry in `SHA256SUMS` with `sha256sum` (or `shasum -a 256`), and only then installs the
executable (mode `0755`). A missing target, missing checksum entry, or checksum mismatch exits
nonzero without modifying the prefix. No Rust toolchain is required.

### From source

Install [mise](https://mise.jdx.dev/), Rust via [rustup](https://rustup.rs/) (pinned in
`rust-toolchain.toml`), and a native compiler/linker. Then, from the repository root:

```sh
mise trust
mise install --locked
mise run install        # cargo install --path . --locked -> ~/.cargo/bin/tran
```

Or install directly with Cargo:

```sh
cargo install --git https://github.com/kharlamenkodev/tui-translator   # ~/.cargo/bin/tran
```

A static musl binary for Linux x86_64 can be built and installed with no runtime dependencies:

```sh
git clone https://github.com/kharlamenkodev/tui-translator && cd tui-translator
mise install --locked
rustup target add x86_64-unknown-linux-musl
mise run build:release
install -m 755 target/x86_64-unknown-linux-musl/release/tran ~/.local/bin/tran
```

The result is a single static binary (`ldd` reports "not a dynamic executable").

## Usage

```sh
tran "How are you?"          # one-shot: auto-detected direction -> "Как дела?"
tran --swap "Привет"         # force the opposite direction
tran --copy "Hello"          # also copy the primary translation to the clipboard
echo "How are you?" | tran   # translate piped stdin
```

`tran [--swap] [--copy] <text>` joins every non-flag argument into the source text. Direction is
auto-detected from the input script (Latin → Russian, Cyrillic → English) and can be forced with
`--swap`. When stdout is not a terminal (pipes, CI), the translation prints as a single plain line
for easy composition; on a terminal it renders the colored, script-aware layout.

## Interactive REPL

Run `tran` with no arguments and a terminal to enter the REPL:

```sh
tran
```

| Key          | Action                                                  |
| ------------ | ------------------------------------------------------- |
| Enter        | Translate the current input (auto-detected direction)   |
| Tab          | Toggle direction `EN → RU` / `RU → EN` and re-translate |
| Ctrl+Y       | Copy the primary translation to the clipboard           |
| Esc / Ctrl+C | Quit the REPL and restore the terminal                  |

## How translation works

Both modes share one translate-and-render pipeline. The backend sits behind a single object-safe
`Translator` trait — `translate(text, from, to) -> Result<Translation, TranslateError>` — selected
at startup by a `BackendConfig` factory.

- **Backends** — a free, keyless Google endpoint is the primary; MyMemory is the fallback. A chain
  tries the next backend on failure and reports the backend that served the result.
- **Direction** — script auto-detection sets the default; Tab (REPL) or `--swap` toggles it.
- **Rendering** — Cyrillic and Latin styled distinctly, language tags, a highlighted primary
  translation, alternatives, and a status line (`backend · direction · latency`).
- **Offline pluggability** — no offline backend ships in v1, but the `Translator` trait is the seam
  it will implement later.

## Current limitations

- **Online only:** translation requires network access; no offline backend ships in v1.
- **English ⇄ Russian only:** other language pairs are out of scope.
- **Keyless backends:** the free endpoints can be rate-limited or change shape; the fallback chain
  and clear error messages (`network`, `rate-limited`, `quota`, `auth`) cover the common failures.
- **Lightweight TUI:** the REPL is a single-line input with a rendered result, not a multi-pane
  editor.

## Future direction

Planned directions include an **offline backend** (a bundled dictionary behind the existing
`Translator` trait), **additional language pairs**, and **history / saved phrases**. These are
development directions only: no delivery dates are claimed.

## Development

```sh
mise run hooks:install     # Conventional Commits validation for this clone
mise run fmt               # rustfmt, Taplo, dprint, shfmt
mise run ci                # complete 16-stage local gate (format, check, clippy, docs, tests, coverage, …)
```

`mise run ci` runs the 16-stage local pipeline (preflight, formatting, type-check, Clippy, docs,
workflow/shell/spelling/commit lints, dependency audits, unit, integration, and doc tests, coverage,
and artifact checks) and records per-stage results in `target/ci/stages.tsv`.

| Source             | Responsibility                                                                |
| ------------------ | ----------------------------------------------------------------------------- |
| `src/main.rs`      | The `tran` binary: argument parsing and mode dispatch (one-shot, stdin, REPL) |
| `src/backends/`    | `google` (primary) and `mymemory` (fallback) clients plus the fallback chain  |
| `src/config.rs`    | Backend selection factory behind `BackendConfig`                              |
| `src/lang.rs`      | `Lang`, `Direction`, and script auto-detection                                |
| `src/model.rs`     | The `Translator` trait, `Translation`, and `TranslateError`                   |
| `src/render.rs`    | Script-aware rendering (colored terminal and plain output)                    |
| `src/repl.rs`      | The interactive ratatui REPL                                                  |
| `src/clipboard.rs` | System clipboard access behind a swappable function                           |

The crate is private (`publish = false`). Visual identity, outlined SVG masters, and the JetBrains
Mono SIL Open Font License 1.1 notice live in the [brand guide](docs/brand/README.md) and
[prepared GitHub metadata](docs/brand/github-metadata.md).

## License

The project is licensed under the [MIT](LICENSE) license.
