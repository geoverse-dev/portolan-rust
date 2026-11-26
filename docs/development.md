# Development

Install Rust via rustup, then `cargo fmt`, `cargo check --all-features`, `cargo test --all-features`, `cargo clippy --all-targets --all-features`. Generate and review Cargo.lock before release; check Rust 1.85 compatibility and dependency licenses. Add coverage tooling (cargo llvm-cov) with an 85% target after initial parity. CI currently runs compile/test/clippy and example; pinned conformance CI and release packaging remain pending. Never publish without approval. The kickoff was generated in an environment without rustc/cargo, so compilation and tests are unverified.
