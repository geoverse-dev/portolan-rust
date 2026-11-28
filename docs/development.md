# Development

Install the toolchain from `rust-toolchain.toml`, plus `cargo-llvm-cov` and `cargo-audit`. Run `make check` for formatting, Clippy, default and feature tests, coverage, audit, example, package, and clean-consumer verification. Run `make check-all` to include shared Conformance.

Coverage requires at least 85% of lines and regions in the native library. The adapter binary is excluded because it only maps the shared wire protocol. CI stores generated Conformance reports as artifacts rather than versioning them.

Rust 1.88 is the verified minimum for the locked dependency graph. Never publish without explicit approval.
