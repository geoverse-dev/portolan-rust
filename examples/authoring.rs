use portolan::*;
fn main() -> Result<()> {
    let graph = CatalogBuilder::new("demo", SPEC_VERSION)
        .title("Demo")
        .description("Example catalog")
        .build();
    let plan = WritePlanner::plan(&graph, &PlanOptions::default())?;
    for op in plan.operations {
        println!("{}", op.key());
    }
    Ok(())
}
