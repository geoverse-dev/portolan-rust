use portolan::*;
use serde_json::{json, Map, Value};
use std::{cell::RefCell, collections::HashMap};
use url::Url;

#[derive(Default)]
struct MemoryTransport {
    resources: HashMap<String, Result<Vec<u8>>>,
    reads: RefCell<Vec<String>>,
}

impl MemoryTransport {
    fn with(mut self, uri: &str, value: Value) -> Self {
        self.resources
            .insert(uri.into(), Ok(serde_json::to_vec(&value).unwrap()));
        self
    }

    fn with_bytes(mut self, uri: &str, value: &[u8]) -> Self {
        self.resources.insert(uri.into(), Ok(value.to_vec()));
        self
    }

    fn with_error(mut self, uri: &str, code: &'static str) -> Self {
        self.resources
            .insert(uri.into(), Err(Error::new(code, "fixture failure")));
        self
    }
}

impl Transport for MemoryTransport {
    fn read(&self, uri: &Url) -> Result<Resource> {
        self.reads.borrow_mut().push(uri.to_string());
        let bytes = self
            .resources
            .get(uri.as_str())
            .cloned()
            .unwrap_or_else(|| Err(Error::new("NOT_FOUND", "missing")))?;
        Ok(Resource {
            uri: uri.clone(),
            bytes,
        })
    }
}

fn root() -> CatalogGraph {
    let graph = CatalogBuilder::new("demo", SPEC_VERSION)
        .title("Demo")
        .description("Catalog")
        .extra_fields(json!({"x-vendor": true}).as_object().unwrap().clone())
        .build();
    let mut editor = CatalogEditor::new(&graph);
    editor
        .set_documentation(DocumentationEntry {
            owner_key: "catalog.json".into(),
            key: "README.md".into(),
            relation: "describedby".into(),
            content: "# Demo\n".into(),
            media_type: "text/markdown".into(),
        })
        .unwrap()
        .set_documentation(DocumentationEntry {
            owner_key: "catalog.json".into(),
            key: "AGENTS.md".into(),
            relation: "agents".into(),
            content: "# Agents\n".into(),
            media_type: "text/markdown".into(),
        })
        .unwrap();
    editor.build()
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
fn tolerant_collection_traversal_keeps_independent_results_and_diagnostics() {
    let transport = MemoryTransport::default()
        .with(
            "https://example.test/catalog.json",
            json!({"type":"Catalog","id":"root","links":[
                {"rel":"child","href":"a.json"},
                {"rel":"child","href":"missing.json?token=secret#fragment"},
                {"rel":"child","href":"broken.json"},
                {"rel":"child","href":"c.json"}
            ]}),
        )
        .with(
            "https://example.test/a.json",
            json!({"type":"Collection","id":"a","links":[]}),
        )
        .with_error(
            "https://example.test/missing.json?token=secret#fragment",
            "NOT_FOUND",
        )
        .with_bytes("https://example.test/broken.json", b"{")
        .with(
            "https://example.test/c.json",
            json!({"type":"Collection","id":"c","links":[]}),
        );
    let catalog = Catalog::open(
        &Url::parse("https://example.test/catalog.json").unwrap(),
        &transport,
    )
    .unwrap();

    assert_eq!(code(catalog.collections(&transport)), "NOT_FOUND");
    let report = catalog
        .collections_with(&transport, &TraversalOptions::tolerant())
        .unwrap();

    assert_eq!(
        report
            .values
            .iter()
            .filter_map(StacDocument::id)
            .collect::<Vec<_>>(),
        ["a", "c"]
    );
    assert!(!report.complete);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        ["NOT_FOUND", "INVALID_JSON"]
    );
    assert_eq!(
        report.diagnostics[0].reference,
        "https://example.test/missing.json"
    );
    assert!(!format!("{:?}", report.diagnostics).contains("secret"));
}

#[test]
fn tolerant_collection_traversal_is_bounded_and_does_not_fetch_forbidden_links() {
    let transport = MemoryTransport::default()
        .with(
            "https://example.test/catalog.json",
            json!({"type":"Catalog","id":"root","links":[
                {"rel":"child","href":"nested.json"},
                {"rel":"child","href":"ftp://example.test/forbidden.json"}
            ]}),
        )
        .with(
            "https://example.test/nested.json",
            json!({"type":"Catalog","id":"nested","links":[
                {"rel":"child","href":"collection.json"}
            ]}),
        )
        .with(
            "https://example.test/collection.json",
            json!({"type":"Collection","id":"too-deep","links":[]}),
        );
    let catalog = Catalog::open(
        &Url::parse("https://example.test/catalog.json").unwrap(),
        &transport,
    )
    .unwrap();
    let options = TraversalOptions::tolerant()
        .with_max_depth(1)
        .with_allowed_schemes(["https"]);
    let report = catalog.collections_with(&transport, &options).unwrap();

    assert!(report.values.is_empty());
    assert!(!report.complete);
    assert_eq!(
        report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        ["TRAVERSAL_LIMIT", "UNSUPPORTED_PROTOCOL"]
    );
    assert!(!transport
        .reads
        .borrow()
        .iter()
        .any(|uri| uri.starts_with("ftp:")));
}

#[test]
fn tolerant_collection_traversal_handles_cycles_and_empty_catalogs() {
    let transport = MemoryTransport::default()
        .with(
            "https://example.test/catalog.json",
            json!({"type":"Catalog","id":"root","links":[{"rel":"child","href":"nested.json"}]}),
        )
        .with(
            "https://example.test/nested.json",
            json!({"type":"Catalog","id":"nested","links":[{"rel":"child","href":"catalog.json"}]}),
        );
    let catalog = Catalog::open(
        &Url::parse("https://example.test/catalog.json").unwrap(),
        &transport,
    )
    .unwrap();
    let report = catalog
        .collections_with(&transport, &TraversalOptions::tolerant())
        .unwrap();

    assert!(report.values.is_empty());
    assert!(report.diagnostics.is_empty());
    assert!(report.complete);
}

#[test]
fn tolerant_recursive_item_traversal_keeps_items_across_failed_links() {
    let transport = MemoryTransport::default()
        .with(
            "https://example.test/catalog.json",
            json!({"type":"Catalog","id":"root","links":[
                {"rel":"item","href":"a.json"},
                {"rel":"item","href":"missing.json"},
                {"rel":"child","href":"nested.json"}
            ]}),
        )
        .with(
            "https://example.test/a.json",
            json!({"type":"Feature","id":"a","links":[]}),
        )
        .with(
            "https://example.test/nested.json",
            json!({"type":"Catalog","id":"nested","links":[
                {"rel":"item","href":"c.json"},
                {"rel":"child","href":"collection.json"}
            ]}),
        )
        .with(
            "https://example.test/c.json",
            json!({"type":"Feature","id":"c","links":[]}),
        )
        .with(
            "https://example.test/collection.json",
            json!({"type":"Collection","id":"stop","links":[
                {"rel":"item","href":"not-discovered.json"}
            ]}),
        );
    let catalog = Catalog::open(
        &Url::parse("https://example.test/catalog.json").unwrap(),
        &transport,
    )
    .unwrap();

    assert_eq!(code(catalog.items_recursive(&transport)), "NOT_FOUND");
    let report = catalog
        .items_recursive_with(&transport, &TraversalOptions::tolerant())
        .unwrap();

    assert_eq!(
        report
            .values
            .iter()
            .filter_map(StacDocument::id)
            .collect::<Vec<_>>(),
        ["a", "c"]
    );
    assert!(!report.complete);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].code, "NOT_FOUND");
    assert_eq!(report.diagnostics[0].operation, "read_item");
    assert!(!transport
        .reads
        .borrow()
        .iter()
        .any(|uri| uri.ends_with("not-discovered.json")));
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
fn reader_parses_host_supplied_bytes_without_io() {
    let uri = Url::parse("https://example.test/catalog.json").unwrap();
    let catalog =
        StacDocument::from_bytes(&uri, br#"{"type":"Catalog","id":"preloaded","links":[]}"#)
            .unwrap();

    assert_eq!(catalog.id(), Some("preloaded"));
    assert_eq!(catalog.uri, uri);
    assert_eq!(
        code(StacDocument::from_bytes(&catalog.uri, b"{")),
        "INVALID_JSON"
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
        code(editor.remove_documentation("missing.md")),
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
    assert_eq!(editor.build().documentation.len(), 2);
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
fn planner_requires_publication_documentation() {
    let mut graph = root();
    graph.documentation.clear();
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );

    let mut graph = root();
    graph.documentation.retain(|entry| entry.key != "AGENTS.md");
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "MISSING_REQUIRED_METADATA"
    );

    for mutate in ["relation", "media_type", "title"] {
        let mut graph = root();
        let readme = graph
            .documentation
            .iter_mut()
            .find(|entry| entry.key == "README.md")
            .unwrap();
        match mutate {
            "relation" => readme.relation = "license".into(),
            "media_type" => readme.media_type = "text/plain".into(),
            _ => readme.content = "No Markdown heading.\n".into(),
        }
        assert_eq!(
            code(WritePlanner::plan(&graph, &PlanOptions::default())),
            "MISSING_REQUIRED_METADATA"
        );
    }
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
        owner_key: "roads/collection.json".into(),
        key: "roads/README.md".into(),
        relation: "describedby".into(),
        content: "# Roads\n".into(),
        media_type: "text/markdown".into(),
    });
    graph.documentation.push(DocumentationEntry {
        owner_key: "roads/collection.json".into(),
        key: "roads/AGENTS.md".into(),
        relation: "agents".into(),
        content: "# Agents\n".into(),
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
    assert_eq!(plan.operations.len(), 8);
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
    assert!(root["links"]
        .as_array()
        .unwrap()
        .iter()
        .any(|link| link["rel"] == "child"));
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
    graph.documents[0]
        .document
        .insert("links".into(), json!([{"rel":"child","href":7}]));
    assert_eq!(
        code(WritePlanner::plan(&graph, &PlanOptions::default())),
        "WRITE_ERROR"
    );
    let mut graph = root();
    graph.documentation.push(DocumentationEntry {
        owner_key: "missing".into(),
        key: "missing/README.md".into(),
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

#[cfg(feature = "arbitrary-precision")]
#[test]
fn arbitrary_precision_preserves_numeric_lexemes_through_authoring() {
    let source = br#"{"type":"Catalog","stac_version":"1.1.0","id":"numbers","title":"Numbers","description":"Numbers","links":[],"x-large":184467440737095516160,"x-decimal":0.123456789012345678901234567890}"#;
    let uri = Url::parse("https://example.test/catalog.json").unwrap();
    let document = StacDocument::from_bytes(&uri, source).unwrap();
    let graph = CatalogGraph {
        spec_version: SPEC_VERSION.into(),
        documents: vec![ManagedDocument {
            key: "catalog.json".into(),
            document: document.data,
            parent_key: None,
            relation: "child".into(),
            link_title: None,
        }],
        documentation: vec![
            DocumentationEntry {
                owner_key: "catalog.json".into(),
                key: "README.md".into(),
                relation: "describedby".into(),
                content: "# Numbers\n".into(),
                media_type: "text/markdown".into(),
            },
            DocumentationEntry {
                owner_key: "catalog.json".into(),
                key: "AGENTS.md".into(),
                relation: "agents".into(),
                content: "# Agents\n".into(),
                media_type: "text/markdown".into(),
            },
        ],
    };
    let mut editor = CatalogEditor::new(&graph);
    editor
        .set_field("catalog.json", "description", json!("Edited"))
        .unwrap();
    let edited = editor.build();

    let plan = WritePlanner::plan(&edited, &PlanOptions::default()).unwrap();
    let content = plan
        .operations
        .iter()
        .find_map(|operation| match operation {
            Operation::Put { key, content } if key == "catalog.json" => Some(content),
            _ => None,
        })
        .unwrap();
    let output = std::str::from_utf8(content).unwrap();

    assert!(output.contains("184467440737095516160"));
    assert!(output.contains("0.123456789012345678901234567890"));
    assert!(output.contains(r#""description":"Edited""#));
}

#[test]
fn planner_rejects_disconnected_and_cyclic_graphs() {
    let mut disconnected = root();
    disconnected.documents.push(ManagedDocument {
        key: "orphan/catalog.json".into(),
        document: json!({"type":"Catalog","stac_version":"1.1.0","id":"orphan","title":"Orphan","description":"Orphan"}).as_object().unwrap().clone(),
        parent_key: None,
        relation: "child".into(),
        link_title: None,
    });
    assert_eq!(
        code(WritePlanner::plan(&disconnected, &PlanOptions::default())),
        "INVALID_REQUEST"
    );

    let mut cyclic = root();
    cyclic.documents.push(ManagedDocument {
        key: "a/catalog.json".into(),
        document:
            json!({"type":"Catalog","stac_version":"1.1.0","id":"a","title":"A","description":"A"})
                .as_object()
                .unwrap()
                .clone(),
        parent_key: Some("b/catalog.json".into()),
        relation: "child".into(),
        link_title: None,
    });
    cyclic.documents.push(ManagedDocument {
        key: "b/catalog.json".into(),
        document:
            json!({"type":"Catalog","stac_version":"1.1.0","id":"b","title":"B","description":"B"})
                .as_object()
                .unwrap()
                .clone(),
        parent_key: Some("a/catalog.json".into()),
        relation: "child".into(),
        link_title: None,
    });
    assert_eq!(
        code(WritePlanner::plan(&cyclic, &PlanOptions::default())),
        "INVALID_REQUEST"
    );
}

#[test]
fn planner_replaces_stale_structural_links_and_preserves_opaque_metadata() {
    let mut graph = root();
    graph.documents[0].document.insert(
        "links".into(),
        json!([
            {"rel":"self","href":"stale.json","type":"text/plain"},
            {"rel":"root","href":"stale-root.json"},
            {"rel":"describedby","href":"README.md","type":"text/plain"},
            {"rel":"describedby","href":"README.md"},
            {"rel":"alternate","href":"https://example.test/catalog.json","x-vendor":true}
        ]),
    );
    graph.documents[0]
        .document
        .insert("x-number".into(), json!(17));

    let plan = WritePlanner::plan(&graph, &PlanOptions::default()).unwrap();
    let document = plan
        .operations
        .iter()
        .find_map(|operation| match operation {
            Operation::Put { key, content } if key == "catalog.json" => {
                Some(serde_json::from_slice::<Value>(content).unwrap())
            }
            _ => None,
        })
        .unwrap();
    let links = document["links"].as_array().unwrap();

    assert!(links.iter().any(|link| {
        link["rel"] == "self"
            && link["href"] == "catalog.json"
            && link["type"] == "application/json"
    }));
    assert_eq!(
        links
            .iter()
            .filter(|link| link["rel"] == "describedby" && link["href"] == "README.md")
            .count(),
        1
    );
    assert!(links.iter().any(|link| {
        link["rel"] == "describedby"
            && link["href"] == "README.md"
            && link["type"] == "text/markdown"
    }));
    assert!(links
        .iter()
        .any(|link| link["rel"] == "root" && link["href"] == "catalog.json"));
    assert!(!links.iter().any(|link| link["href"] == "stale.json"));
    assert!(links.iter().any(|link| {
        link["rel"] == "alternate"
            && link["href"] == "https://example.test/catalog.json"
            && link["x-vendor"] == true
    }));
    assert_eq!(document["x-number"], 17);
}
