#!/usr/bin/env bash
set -euo pipefail

readonly CONFORMANCE_REVISION="v0.5.0"
readonly SOURCE="git+https://github.com/geoverse-dev/portolan-conformance.git@${CONFORMANCE_REVISION}"
readonly ADAPTER="$(pwd)/target/debug/conformance-adapter"
mkdir -p artifacts/conformance
cargo build --locked --all-features --bin conformance-adapter

for profile in read resource-resolution compatibility metadata-validation write traversal-resilience; do
  uvx --from "$SOURCE" portolan-conformance run \
    --profile "$profile" \
    --adapter "$ADAPTER" \
    --report "artifacts/conformance/${profile}.json"
done
