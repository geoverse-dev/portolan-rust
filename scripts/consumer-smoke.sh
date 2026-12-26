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
use portolan::{CatalogBuilder, CatalogEditor, DocumentationEntry, PlanOptions, WritePlanner, SPEC_VERSION};

fn main() {
    let base = CatalogBuilder::new("consumer", SPEC_VERSION)
        .title("Consumer")
        .description("Package smoke test")
        .build();
    let mut editor = CatalogEditor::new(&base);
    editor.set_documentation(DocumentationEntry { owner_key: "catalog.json".into(), key: "README.md".into(), relation: "describedby".into(), content: "# Consumer\n".into(), media_type: "text/markdown".into() }).unwrap();
    editor.set_documentation(DocumentationEntry { owner_key: "catalog.json".into(), key: "AGENTS.md".into(), relation: "agents".into(), content: "# Agents\n".into(), media_type: "text/markdown".into() }).unwrap();
    let graph = editor.build();
    let plan = WritePlanner::plan(&graph, &PlanOptions::default()).unwrap();
    assert!(plan.operations.iter().any(|operation| operation.key() == "catalog.json"));
}
EOF
cargo run --manifest-path "$CONSUMER_DIR/Cargo.toml" --quiet
echo "consumer smoke passed: packaged crate compiles and runs"
