# Scope

Mirror the shared SDK behavior, not another language's signatures. Native typed Catalog, Collection, Item, Link, and Asset models preserve raw JSON. Local and optional synchronous HTTP transports implement reading. Graph authoring supports copy-on-write editing, documentation, deterministic plans, and explicit managed deletion.

Metadata validation covers the shared Portolan 0.2.0 and 0.3.0 profile. It does not inspect asset bytes, CORS, range support, or live hosting. Rashid remains the complete validator. There is no geospatial processing, asset checksum calculation, storage publishing, registry client, or implicit filesystem I/O in authoring. Applications can provide a custom `Transport`.

Recursive collection traversal is strict by default. Tolerant traversal is an
explicit policy. It returns partial values, diagnostics, and a completeness
flag. Callers can set depth, document, and URI scheme limits. Diagnostics omit
credentials, query strings, and fragments. The SDK does not retry failed
requests automatically.

The metadata core supports `wasm32-unknown-unknown` as a compile-verified
target. Parsing, URI resolution, graph editing, and write planning remain
portable. `FileTransport`, `open_path`, and the blocking `http` feature are
native-only. Browser network transport and runtime execution are not claimed.

The default `arbitrary-precision` feature preserves JSON number lexemes across
reading, editing, and planning. Builds without default features use standard
`serde_json` number handling and do not claim the same lexical fidelity.
