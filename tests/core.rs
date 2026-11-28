use portolan::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use url::Url;

#[derive(Default)]
struct MemoryTransport {
    documents: HashMap<String, Value>,
}

impl MemoryTransport {
    fn with(mut self, uri: &str, value: Value) -> Self {
        self.documents.insert(uri.into(), value);
        self
    }
}

impl Transport for MemoryTransport {
    fn read(&self, uri: &Url) -> Result<Resource> {
        let value = self
            .documents
            .get(uri.as_str())
            .ok_or_else(|| Error::new("NOT_FOUND", "missing"))?;
        Ok(Resource {
            uri: uri.clone(),
            bytes: serde_json::to_vec(value).unwrap(),
        })
    }
}

fn root() -> CatalogGraph {
    CatalogBuilder::new("demo", SPEC_VERSION)
        .title("Demo")
        .description("Catalog")
        .extra_fields(json!({"x-vendor": true}).as_object().unwrap().clone())
        .build()
}

fn code(result: Result<impl Sized>) -> &'static str {
    match result {
        Ok(_) => panic!("expected domain error"),
        Err(error) => error.code,
    }
}

#[test]
fn reader_traverses_catalogs_items_assets_and_cycles() {
    let transport = MemoryTransport::default()
        .with(
            "https://example.test/catalog.json",
            json!({"type":"Catalog","id":"root","title":"Root","description":"Root","links":[{"rel":"child","href":"nested/catalog.json"}]}),
        )
        .with(
            "https://example.test/nested/catalog.json",
            json!({"type":"Catalog","id":"nested","links":[{"rel":"child","href":"../catalog.json"},{"rel":"child","href":"collection.json"}]}),
        )
        .with(
            "https://example.test/nested/collection.json",
            json!({"type":"Collection","id":"roads","title":"Roads","links":[{"rel":"item","href":"item.json"}],"assets":{"data":{"href":"../roads.parquet","roles":["data"],"x-extra":true}}}),
        )
        .with(
            "https://example.test/nested/item.json",
            json!({"type":"Feature","id":"road-1"}),
        );
    let uri = Url::parse("https://example.test/catalog.json").unwrap();
    let catalog = Catalog::open(&uri, &transport).unwrap();
    assert_eq!(catalog.id(), Some("root"));
    assert_eq!(catalog.title(), Some("Root"));
    assert_eq!(catalog.description(), Some("Root"));
    let collections = catalog.collections(&transport).unwrap();
    assert_eq!(collections.len(), 1);
    let assets = collections[0].assets().unwrap();
    assert_eq!(assets[0].key, "data");
    assert_eq!(assets[0].href, "../roads.parquet");
    assert_eq!(
        assets[0].resolved_href.as_str(),
        "https://example.test/roads.parquet"
    );
    assert_eq!(
        collections[0].items(&transport).unwrap()[0].id(),
        Some("road-1")
    );
    assert_eq!(catalog.items_recursive(&transport).unwrap().len(), 0);
    assert!(is_stac_metadata(&json!({"type":"Feature"})));
    assert!(!is_stac_metadata(&json!({"type":"Other"})));
}

#[test]
fn reader_maps_invalid_documents_and_paths() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing.json");
    assert_eq!(code(StacDocument::open_path(&missing)), "NOT_FOUND");
    let malformed = directory.path().join("malformed.json");
    std::fs::write(&malformed, "{").unwrap();
    assert_eq!(code(StacDocument::open_path(&malformed)), "INVALID_JSON");
    let array = directory.path().join("array.json");
    std::fs::write(&array, "[]").unwrap();
    assert_eq!(code(StacDocument::open_path(&array)), "INVALID_JSON");
    let item = directory.path().join("item.json");
    std::fs::write(&item, r#"{"type":"Feature","id":"item"}"#).unwrap();
    assert_eq!(code(Catalog::open_path(&item)), "READ_ERROR");
    assert!(Item::open_path(&item).is_ok());

    for document in [
        json!({"type":"Catalog","links":"bad"}),
        json!({"type":"Catalog","links":[7]}),
        json!({"type":"Catalog","links":[{"rel":"child"}]}),
        json!({"type":"Catalog","links":[{"href":"child.json"}]}),
        json!({"type":"Catalog","assets":"bad"}),
        json!({"type":"Catalog","assets":{"data":7}}),
        json!({"type":"Catalog","assets":{"data":{}}}),
    ] {
        let document = StacDocument {
            uri: Url::parse("https://example.test/catalog.json").unwrap(),
            data: document.as_object().unwrap().clone(),
        };
        assert!(document.links().is_err() || document.assets().is_err());
    }
    assert_eq!(
        resolve_href(
            &Url::parse("https://x/catalog.json").unwrap(),
            "s3://bucket/data"
        )
        .unwrap()
        .as_str(),
        "s3://bucket/data"
    );
}

#[test]
fn typed_readers_check_document_type() {
    let transport = MemoryTransport::default()
        .with("https://x/catalog.json", json!({"type":"Catalog"}))
        .with("https://x/collection.json", json!({"type":"Collection"}))
        .with("https://x/item.json", json!({"type":"Feature"}));
    assert!(Catalog::open(&Url::parse("https://x/catalog.json").unwrap(), &transport).is_ok());
    assert!(Collection::open(
        &Url::parse("https://x/collection.json").unwrap(),
        &transport
    )
    .is_ok());
    assert!(Item::open(&Url::parse("https://x/item.json").unwrap(), &transport).is_ok());
    assert_eq!(
        code(Catalog::open(
            &Url::parse("https://x/item.json").unwrap(),
            &transport
        )),
        "READ_ERROR"
    );
}

#[test]
fn editor_covers_documents_assets_and_documentation() {
    let graph = root();
    let mut editor = CatalogEditor::new(&graph);
    assert_eq!(
        code(editor.set_field("missing", "title", json!("x"))),
        "INVALID_REQUEST"
    );
    assert_eq!(
        code(editor.add_document(graph.documents[0].clone())),
        "DUPLICATE_OUTPUT_KEY"
    );
    assert_eq!(
        code(editor.remove_document("catalog.json")),
        "MISSING_REQUIRED_METADATA"
    );
    assert_eq!(
        code(editor.remove_documentation("README.md")),
        "INVALID_REQUEST"
    );
    assert_eq!(
        code(editor.remove_asset("catalog.json", "data")),
        "INVALID_REQUEST"
    );
    editor
        .set_asset(
            "catalog.json",
            "data",
            json!({"href":"https://x/data.parquet"})
                .as_object()
                .unwrap()
                .clone(),
        )
        .unwrap()
        .remove_asset("catalog.json", "data")
        .unwrap();
    let documentation = DocumentationEntry {
        owner_key: "catalog.json".into(),
        key: "README.md".into(),
        relation: "describedby".into(),
        content: "# Demo\n".into(),
        media_type: "text/markdown".into(),
    };
    editor.set_documentation(documentation.clone()).unwrap();
    editor.set_documentation(documentation).unwrap();
    editor.remove_documentation("README.md").unwrap();
    assert_eq!(
        code(editor.set_documentation(DocumentationEntry {
            owner_key: "missing".into(),
            key: "README.md".into(),
            relation: "describedby".into(),
            content: String::new(),
            media_type: "text/markdown".into(),
        })),
        "MISSING_REQUIRED_METADATA"
    );
}

#[test]
fn editor_removes_descendants_and_owned_documentation() {
    let mut graph = root();
    graph.documents.push(ManagedDocument {
        key: "nested/catalog.json".into(),
        document: json!({"type":"Catalog"}).as_object().unwrap().clone(),
        parent_key: Some("catalog.json".into()),
        relation: "child".into(),
        link_title: Some("Nested".into()),
    });
    graph.documents.push(ManagedDocument {
        key: "nested/collection.json".into(),
        document: json!({"type":"Collection"}).as_object().unwrap().clone(),
        parent_key: Some("nested/catalog.json".into()),
        relation: "child".into(),
        link_title: Some("Collection".into()),
    });
    graph.documentation.push(DocumentationEntry {
        owner_key: "nested/catalog.json".into(),
        key: "nested/README.md".into(),
        relation: "describedby".into(),
        content: String::new(),
        media_type: "text/markdown".into(),
    });
    let mut editor = CatalogEditor::new(&graph);
    editor.remove_document("nested/catalog.json").unwrap();
    assert_eq!(editor.build().documents.len(), 1);
    assert!(editor.build().documentation.is_empty());
}

#[test]
fn planner_reports_preflight_errors() {
    let planner = |graph: &CatalogGraph, options: PlanOptions| WritePlanner::plan(graph, &options);
    let mut graph = root();
    graph.spec_version = "0.2.0".into();
    assert_eq!(
        code(planner(&graph, PlanOptions::default())),
        "UNSUPPORTED_SPEC_VERSION"
    );
    let mut graph = root();
    graph.documents[0].key = "/catalog.json".into();
    assert_eq!(
        code(planner(&graph, PlanOptions::default())),
        "INVALID_OUTPUT_PATH"
    );
    let mut graph = root();
    graph.documents.push(graph.documents[0].clone());
    assert_eq!(
        code(planner(&graph, PlanOptions::default())),
        "DUPLICATE_OUTPUT_KEY"
    );
    let mut graph = root();
    graph.documents[0].document.remove("title");
    assert_eq!(
        code(planner(&graph, PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );
    let mut graph = root();
    graph.documents[0]
        .document
        .insert("type".into(), json!("Unknown"));
    assert_eq!(
        code(planner(&graph, PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );
    assert_eq!(
        code(planner(
            &root(),
            PlanOptions {
                prior_managed_keys: vec![],
                key_prefix: "../bad".into()
            }
        )),
        "INVALID_OUTPUT_PATH"
    );
}

#[test]
fn planner_generates_nested_links_docs_prefix_and_deletes() {
    let mut graph = root();
    graph.documents.push(ManagedDocument {
        key: "roads/collection.json".into(),
        document: json!({"type":"Collection","stac_version":"1.1.0","id":"roads","title":"Roads","description":"Roads","license":"CC-BY-4.0","extent":{}}).as_object().unwrap().clone(),
        parent_key: Some("catalog.json".into()),
        relation: "child".into(),
        link_title: None,
    });
    graph.documents.push(ManagedDocument {
        key: "roads/item.json".into(),
        document: json!({"type":"Feature","stac_version":"1.1.0","id":"road-1","collection":"roads","properties":{"title":"Road 1"}}).as_object().unwrap().clone(),
        parent_key: Some("roads/collection.json".into()),
        relation: "item".into(),
        link_title: None,
    });
    graph.documentation.push(DocumentationEntry {
        owner_key: "catalog.json".into(),
        key: "README.md".into(),
        relation: "describedby".into(),
        content: "# Demo\n".into(),
        media_type: "text/markdown".into(),
    });
    let plan = WritePlanner::plan(
        &graph,
        &PlanOptions {
            prior_managed_keys: vec!["old.json".into()],
            key_prefix: "release".into(),
        },
    )
    .unwrap();
    assert_eq!(plan.operations.len(), 5);
    assert_eq!(
        plan.operations[0],
        Operation::Delete {
            key: "old.json".into()
        }
    );
    assert!(plan
        .operations
        .iter()
        .any(|operation| operation.key() == "release/README.md"));
    let root = plan
        .operations
        .iter()
        .find_map(|operation| match operation {
            Operation::Put { key, content } if key == "release/catalog.json" => {
                Some(serde_json::from_slice::<Value>(content).unwrap())
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(root["links"][0]["rel"], "child");
}

#[test]
fn planner_rejects_invalid_relationships_links_and_owners() {
    let mut graph = root();
    graph.documents.push(ManagedDocument { key: "child.json".into(), document: json!({"type":"Catalog","stac_version":"1.1.0","id":"child","title":"Child","description":"Child"}).as_object().unwrap().clone(), parent_key: Some("missing.json".into()), relation: "child".into(), link_title: None });
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );
    graph.documents[1].parent_key = Some("catalog.json".into());
    graph.documents[1].relation = "invalid".into();
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "INVALID_REQUEST"
    );
    let mut graph = root();
    graph.documents[0]
        .document
        .insert("links".into(), json!("bad"));
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "WRITE_ERROR"
    );
    let mut graph = root();
    graph.documentation.push(DocumentationEntry {
        owner_key: "missing".into(),
        key: "README.md".into(),
        relation: "describedby".into(),
        content: String::new(),
        media_type: "text/markdown".into(),
    });
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );
}

#[test]
fn validation_is_version_aware_and_reports_scope() {
    let root_uri = "https://x/catalog.json";
    let transport = MemoryTransport::default()
        .with(root_uri, json!({"type":"Catalog","id":"demo","description":"Demo","stac_extensions":["https://schemas.portolan-sdi.org/portolan/v0.3.0/schema.json"],"links":[{"rel":"child","href":"collection.json"}]}))
        .with("https://x/collection.json", json!({"type":"Collection","id":"roads","title":"Roads","assets":{"data":{"href":"s3://bucket/data","alternate":{"https":{"href":"https://x/data"}}}}}));
    let catalog = Catalog::open(&Url::parse(root_uri).unwrap(), &transport).unwrap();
    let result = validate_metadata(&catalog, &transport).unwrap();
    assert!(!result.is_valid());
    assert_eq!(result.spec_version.as_deref(), Some("0.3.0"));
    assert_eq!(result.findings[0].code, "PTL-TTL-001");
    assert_eq!(result.findings[1].severity, ValidationSeverity::Warning);
    assert!(result.checked_scopes.contains("portolan-metadata"));
    assert!(result.unchecked_scopes.contains("asset-bytes"));

    let missing = Catalog(StacDocument {
        uri: Url::parse(root_uri).unwrap(),
        data: json!({"type":"Catalog","id":"demo","title":"Demo"})
            .as_object()
            .unwrap()
            .clone(),
    });
    assert_eq!(
        validate_metadata(&missing, &transport).unwrap().findings[0].code,
        "PTL-CNF-001"
    );
    let unsupported = Catalog(StacDocument { uri: Url::parse(root_uri).unwrap(), data: json!({"type":"Catalog","id":"demo","title":"Demo","stac_extensions":["https://schemas.portolan-sdi.org/portolan/v9.9.9/schema.json"]}).as_object().unwrap().clone() });
    assert_eq!(
        code(validate_metadata(&unsupported, &transport)),
        "UNSUPPORTED_PROFILE"
    );
}

#[test]
fn graph_deserialization_and_error_display_are_stable() {
    assert_eq!(code(CatalogGraph::from_value(json!({}))), "INVALID_REQUEST");
    assert_eq!(
        Error::new("READ_ERROR", "broken").to_string(),
        "READ_ERROR: broken"
    );
    let graph =
        CatalogGraph::from_value(json!({"spec_version":"0.3.0","documents":[],"documentation":[]}))
            .unwrap();
    assert!(graph.documents.is_empty());
    let object = Map::new();
    assert_eq!(serialize_document(&object).unwrap(), b"{}\n");
}
