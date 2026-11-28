#!/usr/bin/env bash
set -euo pipefail

readonly CONFORMANCE_REVISION="0f7f1b1c20be80e7705b2fe1a6e32b6ef26379a9"
readonly SOURCE="git+https://github.com/geoverse-dev/portolan-conformance.git@${CONFORMANCE_REVISION}"
readonly ADAPTER="$(pwd)/target/debug/conformance-adapter"
mkdir -p artifacts/conformance
cargo build --locked --all-features --bin conformance-adapter

for profile in read resource-resolution compatibility metadata-validation write; do
  uvx --from "$SOURCE" portolan-conformance run \
    --profile "$profile" \
    --adapter "$ADAPTER" \
    --report "artifacts/conformance/${profile}.json"
done
