# Portolan Rust

A native Rust SDK for reading and authoring Portolan metadata, part of the [geoverse.dev](https://geoverse.dev) SDK ecosystem. This is a v0.1.0 kickoff, not a published or conformance-certified release.

## Quick start

```sh
cargo test --all-features
cargo run --example authoring
```

```rust
use portolan::{CatalogBuilder, WritePlanner, PlanOptions, SPEC_VERSION};
let graph = CatalogBuilder::new("demo", SPEC_VERSION)
    .title("Demo").description("Example catalog").build();
let plan = WritePlanner::plan(&graph, &PlanOptions::default())?;
# Ok::<(), portolan::Error>(())
```

The caller owns persistence. Plans contain relative keys and UTF-8 bytes, not storage credentials. Read local metadata with `Catalog::open_path`; enable `http` for the optional blocking HTTP transport. No geospatial asset downloads or conversion.

See [scope](docs/scope.md), [authoring](docs/authoring.md), [examples](docs/examples.md), [conformance](docs/conformance.md), [development](docs/development.md), and [implementation plan](docs/implementation-plan.md).

Apache-2.0. Rust 1.85 baseline proposed; dependency resolution and MSRV must be verified before release. No CLI, Python, Rashid or conformance runtime dependency.
