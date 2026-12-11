#!/bin/sh
set -eu

git rev-parse --is-inside-work-tree >/dev/null
if ! git rev-parse --verify --quiet HEAD >/dev/null; then
  printf '%s\n' 'No commits exist yet; no recorded commit messages need validation.'
  exit 0
fi

commit_workspace=$(mktemp -d "${TMPDIR:-/tmp}/tui-translator-commit-check.XXXXXX")
trap 'rm -rf "$commit_workspace"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

git rev-list HEAD >"$commit_workspace/revisions"
while IFS= read -r commit_revision; do
  git log -1 --format=%B "$commit_revision" >"$commit_workspace/message"
  if ! .githooks/commit-msg "$commit_workspace/message" >/dev/null; then
    printf 'Conventional Commits validation failed for %s\n' "$commit_revision" >&2
    exit 1
  fi
done <"$commit_workspace/revisions"
printf '%s\n' 'All commit messages reachable from HEAD satisfy the repository hook.'
