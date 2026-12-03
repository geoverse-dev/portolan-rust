# Portolan Rust

A native Rust SDK for reading, validating, and authoring Portolan metadata, part of the [geoverse.dev](https://geoverse.dev) SDK ecosystem. Version `1.0.0-rc.2` aligns the SDK with Portolan Conformance v0.7.0.

## Quick start

```sh
make check
make conformance
```

After publication, add the crate with:

```sh
cargo add portolan-rust@1.0.0-rc.2
```

The package name is `portolan-rust`. Rust code imports its library as
`portolan`.

```rust
use portolan::{CatalogBuilder, WritePlanner, PlanOptions, SPEC_VERSION};
let graph = CatalogBuilder::new("demo", SPEC_VERSION)
    .title("Demo").description("Example catalog").build();
let plan = WritePlanner::plan(&graph, &PlanOptions::default())?;
# Ok::<(), portolan::Error>(())
```

The caller owns persistence. Plans contain relative keys and UTF-8 bytes, not storage credentials. Read local metadata with `Catalog::open_path`; enable `http` for the optional blocking HTTP transport. No geospatial asset downloads or conversion.

`Catalog::collections()` keeps its strict behavior. Use
`collections_with()` and `TraversalOptions::tolerant()` when independent
branches should continue after a child failure. The returned report includes
successful collections, structured diagnostics, and a completeness flag.

The metadata core compiles for `wasm32-unknown-unknown`. It supports parsing
host-supplied bytes, custom synchronous transports, graph editing, and write
planning. Native filesystem APIs are not exposed on WASM. The blocking `http`
feature is unsupported on WASM and does not provide browser `fetch()`.

The default `arbitrary-precision` feature preserves JSON number lexemes that
do not fit Rust's standard integer and floating-point representations. Disable
default features only when standard `serde_json` numeric behavior is enough.

See [scope](docs/scope.md), [traversal](docs/traversal.md), [authoring](docs/authoring.md), [examples](docs/examples.md), [conformance](docs/conformance.md), [development](docs/development.md), and [implementation plan](docs/implementation-plan.md).

Apache-2.0. Rust 1.88 or later. No CLI, Python, Rashid, or Conformance runtime dependency. Use Rashid for complete catalog validation.

## Release verification

Run `make release-check` from a clean checkout. It executes all native gates,
Conformance, package inspection, a clean consumer build, and
`cargo publish --dry-run`.

The first crates.io version requires a local token and an exact Git tag. Run
`make publish-first CONFIRM_PUBLISH=1` only after reviewing the packaged crate.
Later versions use the manually approved Trusted Publishing workflow.
