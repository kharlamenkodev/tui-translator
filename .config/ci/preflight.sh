#!/bin/sh
set -eu

mise tasks validate
for pipeline_file in Cargo.lock mise.lock rust-toolchain.toml; do
  if [ ! -s "$pipeline_file" ]; then
    printf 'Missing or empty required file: %s\n' "$pipeline_file" >&2
    exit 1
  fi
done
if [ "$(mise ls --missing --json)" != '{}' ]; then
  printf '%s\n' 'Selected development tools are missing. Run mise install --locked first.' >&2
  exit 1
fi
git rev-parse --is-inside-work-tree >/dev/null
if [ "$(git config --get core.hooksPath || true)" != '.githooks' ] || [ ! -x .githooks/commit-msg ]; then
  printf '%s\n' 'The repository commit hook must be executable and enabled. Run mise run hooks:install.' >&2
  exit 1
fi
