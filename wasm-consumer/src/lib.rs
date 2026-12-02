use portolan::{CatalogBuilder, PlanOptions, StacDocument, WritePlanner, SPEC_VERSION};
use url::Url;

pub fn parse_and_plan() -> portolan::Result<(String, usize)> {
    let uri = Url::parse("https://example.test/catalog.json")
        .map_err(|error| portolan::Error::new("READ_ERROR", error.to_string()))?;
    let document = StacDocument::from_bytes(
        &uri,
        br#"{"type":"Catalog","id":"wasm","links":[]}"#,
    )?;
    let graph = CatalogBuilder::new("wasm", SPEC_VERSION)
        .title("WASM")
        .description("Portable metadata core")
        .build();
    let plan = WritePlanner::plan(&graph, &PlanOptions::default())?;
    Ok((document.id().unwrap_or_default().into(), plan.operations.len()))
}
