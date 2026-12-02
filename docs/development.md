# Development

Install the toolchain from `rust-toolchain.toml`, plus `cargo-llvm-cov` and `cargo-audit`. Run `make check` for formatting, Clippy, default and feature tests, coverage, audit, example, package, and clean-consumer verification. Run `make check-all` to include shared Conformance.

Coverage requires at least 85% of lines and regions in the native library. The adapter binary is excluded because it only maps the shared wire protocol. CI stores generated Conformance reports as artifacts rather than versioning them.

Rust 1.88 is the verified minimum for the locked dependency graph. Never publish without explicit approval.

Install the WASM target before running the full gate:

```sh
rustup target add --toolchain 1.88.0 wasm32-unknown-unknown
make wasm
```

The WASM gate compiles the library with default and disabled default features.
It also compiles the standalone consumer under `wasm-consumer/`. This is a
compile-only guarantee. It does not test a browser runtime or browser HTTP.

Default builds enable `arbitrary-precision`. The no-default-features test and
WASM build verify that the SDK also compiles with standard `serde_json`
numbers. Precision fidelity tests run when the feature is enabled.

Run `make release-check` before a release. The first crates.io publication uses
`make publish-first CONFIRM_PUBLISH=1` from an exact version tag and a clean
worktree. Future publications use `.github/workflows/publish-crate.yml` after
the crate owner configures Trusted Publishing on crates.io.
