use portolan::*;
use serde_json::json;
fn graph() -> CatalogGraph {
    let graph = CatalogBuilder::new("demo", SPEC_VERSION)
        .title("Demo")
        .description("Example")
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
#[test]
fn deterministic() {
    let g = graph();
    let a = WritePlanner::plan(&g, &PlanOptions::default()).unwrap();
    assert_eq!(a, WritePlanner::plan(&g, &PlanOptions::default()).unwrap());
    assert_eq!(a.operations.len(), 3);
}
#[test]
fn copy_on_write() {
    let g = graph();
    let mut e = CatalogEditor::new(&g);
    e.set_field("catalog.json", "title", json!("New")).unwrap();
    assert_eq!(g.documents[0].document["title"], "Demo");
    assert_eq!(e.build().documents[0].document["title"], "New");
}
#[test]
fn managed_delete() {
    let p = WritePlanner::plan(
        &graph(),
        &PlanOptions {
            prior_managed_keys: vec!["old.json".into()],
            key_prefix: String::new(),
        },
    )
    .unwrap();
    assert!(p.operations.contains(&Operation::Delete {
        key: "old.json".into()
    }));
}
#[test]
fn unsafe_key() {
    let mut g = graph();
    g.documents[0].key = "../catalog.json".into();
    assert_eq!(
        WritePlanner::plan(&g, &PlanOptions::default())
            .unwrap_err()
            .code,
        "INVALID_OUTPUT_PATH"
    );
}
#[test]
fn roundtrip() {
    let p = WritePlanner::plan(&graph(), &PlanOptions::default()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for op in p.operations {
        if let Operation::Put { key, content } = op {
            std::fs::write(dir.path().join(key), content).unwrap();
        }
    }
    let c = Catalog::open_path(dir.path()).unwrap();
    assert_eq!(c.id(), Some("demo"));
    assert!(c.links().unwrap().iter().any(|l| l.rel == "root"));
}
