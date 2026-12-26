use portolan::*;
fn main() -> Result<()> {
    let base = CatalogBuilder::new("demo", SPEC_VERSION)
        .title("Demo")
        .description("Example catalog")
        .build();
    let mut editor = CatalogEditor::new(&base);
    editor.set_documentation(DocumentationEntry {
        owner_key: "catalog.json".into(),
        key: "README.md".into(),
        relation: "describedby".into(),
        content: "# Demo\n".into(),
        media_type: "text/markdown".into(),
    })?;
    editor.set_documentation(DocumentationEntry {
        owner_key: "catalog.json".into(),
        key: "AGENTS.md".into(),
        relation: "agents".into(),
        content: "# Agents\n".into(),
        media_type: "text/markdown".into(),
    })?;
    let graph = editor.build();
    let plan = WritePlanner::plan(&graph, &PlanOptions::default())?;
    for op in plan.operations {
        println!("{}", op.key());
    }
    Ok(())
}
