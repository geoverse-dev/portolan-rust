.PHONY: build format lint test coverage audit conformance example package consumer check check-all clean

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
	cargo package --locked --allow-dirty

consumer:
	bash scripts/consumer-smoke.sh

check: format lint test coverage audit example package consumer

check-all: check conformance

clean:
	cargo clean
