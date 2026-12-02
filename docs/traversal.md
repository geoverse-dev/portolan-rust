# Catalog traversal

`Catalog::collections()` and `Catalog::items_recursive()` preserve the strict
APIs from `1.0.0-rc.1`. They return an error when a required linked document
cannot be read or parsed.

Use tolerant traversal when partial discovery is useful:

```rust
use portolan::{Catalog, TraversalOptions};

# fn example(catalog: &Catalog, transport: &dyn portolan::Transport) -> portolan::Result<()> {
let options = TraversalOptions::tolerant()
    .with_max_depth(32)
    .with_max_documents(1_000)
    .with_allowed_schemes(["https"]);
let report = catalog.collections_with(transport, &options)?;

for collection in report.values {
    println!("{}", collection.id().unwrap_or("<missing id>"));
}
for diagnostic in report.diagnostics {
    eprintln!("{}: {}", diagnostic.code, diagnostic.reference);
}
assert!(report.complete);
# Ok(())
# }
```

Use `items_recursive_with()` with the same options to retain items from
independent catalog branches. Recursive item traversal still stops at child
collections, as the strict API does.

A root failure still returns an error. A child failure produces a diagnostic
and marks the report incomplete. Independent branches continue. Cycles are
detected and do not make a valid traversal incomplete.

The default tolerant policy limits depth to 256 documents and total discovery
to 10,000 documents. An empty scheme allowlist delegates scheme support to the
transport. Set an allowlist when the application must restrict outbound
references.

Diagnostics use stable codes. Their references omit credentials, query
strings, and fragments. Applications must not treat an incomplete report as a
complete catalog inventory.
