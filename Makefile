.PHONY: build format lint test wasm coverage audit conformance example package package-list publish-dry-run consumer check check-all release-check publish-first clean

build:
	cargo build --locked --all-features

format:
	cargo fmt --all -- --check

lint:
	cargo clippy --locked --all-targets --all-features -- -D warnings

test:
	cargo test --locked
	cargo test --locked --all-features
	cargo test --locked --no-default-features
	cargo test --locked --doc

wasm:
	cargo check --locked --lib --target wasm32-unknown-unknown --no-default-features
	cargo check --locked --lib --target wasm32-unknown-unknown
	cargo check --locked --manifest-path wasm-consumer/Cargo.toml --target wasm32-unknown-unknown

coverage:
	cargo llvm-cov --locked --all-features --lib --tests \
		--ignore-filename-regex 'src/bin/' \
		--fail-under-lines 85 --fail-under-regions 85 --summary-only

audit:
	cargo audit

conformance:
	bash scripts/run-conformance.sh

example:
	cargo run --locked --example authoring

package:
	cargo package --locked

package-list:
	cargo package --locked --list

publish-dry-run:
	cargo publish --locked --dry-run

consumer:
	bash scripts/consumer-smoke.sh

check: format lint test wasm coverage audit example package consumer

check-all: check conformance

release-check: check-all package-list publish-dry-run

publish-first: release-check
	@test "$(CONFIRM_PUBLISH)" = "1" || { echo "Set CONFIRM_PUBLISH=1 after reviewing the packaged crate." >&2; exit 2; }
	@version=$$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1); \
		test "$$(git describe --exact-match --tags HEAD)" = "v$$version" || { echo "HEAD must have the exact tag v$$version." >&2; exit 2; }
	@test -z "$$(git status --porcelain)" || { echo "The worktree must be clean." >&2; exit 2; }
	cargo publish --locked

clean:
	cargo clean
