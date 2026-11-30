#!/usr/bin/env bash
set -euo pipefail

cargo package --locked --allow-dirty --no-verify >/dev/null
readonly PACKAGE_VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
test -n "$PACKAGE_VERSION"
readonly PACKAGE_DIR="$(pwd)/target/package/portolan-rust-${PACKAGE_VERSION}"
readonly CONSUMER_DIR="$(mktemp -d)"
trap 'rm -rf -- "$CONSUMER_DIR"' EXIT

cat > "$CONSUMER_DIR/Cargo.toml" <<EOF
[package]
name = "portolan-consumer-smoke"
version = "0.0.0"
edition = "2021"

[dependencies]
portolan-rust = { path = "$PACKAGE_DIR" }
EOF
mkdir -p "$CONSUMER_DIR/src"
cat > "$CONSUMER_DIR/src/main.rs" <<'EOF'
use portolan::{CatalogBuilder, PlanOptions, WritePlanner, SPEC_VERSION};

fn main() {
    let graph = CatalogBuilder::new("consumer", SPEC_VERSION)
        .title("Consumer")
        .description("Package smoke test")
        .build();
    let plan = WritePlanner::plan(&graph, &PlanOptions::default()).unwrap();
    assert_eq!(plan.operations[0].key(), "catalog.json");
}
EOF
cargo run --manifest-path "$CONSUMER_DIR/Cargo.toml" --quiet
echo "consumer smoke passed: packaged crate compiles and runs"
