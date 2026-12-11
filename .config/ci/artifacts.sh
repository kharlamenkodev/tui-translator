#!/bin/sh
set -eu

for pipeline_artifact in target/nextest/ci/junit.xml target/coverage/html/index.html target/coverage/lcov.info target/coverage/cobertura.xml target/coverage/summary.json target/ci/stages.tsv; do
  if [ ! -s "$pipeline_artifact" ]; then
    printf 'Missing or empty pipeline artifact: %s\n' "$pipeline_artifact" >&2
    exit 1
  fi
done

printf '%s\n' 'Test, coverage, and stage-measurement artifacts are present and nonempty.'
