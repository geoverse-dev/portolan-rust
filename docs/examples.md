# Examples

Run `cargo run --example authoring`. For local reading use `Catalog::open_path(std::path::Path::new("catalog.json"))`. For remote reading enable `http` and pass `HttpTransport::new()?` to `Catalog::open(&url::Url::parse(uri)?, &transport)` (handle URL parse errors separately). The `Transport` trait returns bytes and final URI after redirects. `StacDocument::assets()` resolves references without reading asset bytes. The roundtrip test demonstrates caller-owned temporary filesystem materialization; it is not a production sink.
