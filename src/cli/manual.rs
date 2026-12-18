use super::*;
const DOCS: &[(&str, &str)] = &[
    ("testing", include_str!("../../docs/testing.md")),
    ("testing.ru", include_str!("../../docs/testing.ru.md")),
    ("immutable", include_str!("../../docs/immutable.md")),
    ("immutable.ru", include_str!("../../docs/immutable.ru.md")),
    ("acceptance", include_str!("../../docs/acceptance.md")),
    ("acceptance.ru", include_str!("../../docs/acceptance.ru.md")),
    ("architecture", include_str!("../../docs/architecture.md")),
    ("cli-matrix", include_str!("../../docs/cli-matrix.md")),
    ("cli", include_str!("../../docs/cli.md")),
    ("community", include_str!("../../docs/community.md")),
    ("components", include_str!("../../docs/components.md")),
    ("extensions", include_str!("../../docs/extensions.md")),
    ("features", include_str!("../../docs/features.md")),
    ("features.ru", include_str!("../../docs/features.ru.md")),
    ("grid", include_str!("../../docs/grid.md")),
    ("guide/README", include_str!("../../docs/guide/README.md")),
    (
        "guide/README.ru",
        include_str!("../../docs/guide/README.ru.md"),
    ),
    ("guide/admin", include_str!("../../docs/guide/admin.md")),
    (
        "guide/admin.ru",
        include_str!("../../docs/guide/admin.ru.md"),
    ),
    ("guide/agents", include_str!("../../docs/guide/agents.md")),
    (
        "guide/agents.ru",
        include_str!("../../docs/guide/agents.ru.md"),
    ),
    ("guide/bulk", include_str!("../../docs/guide/bulk.md")),
    ("guide/bulk.ru", include_str!("../../docs/guide/bulk.ru.md")),
    ("guide/design", include_str!("../../docs/guide/design.md")),
    (
        "guide/design.ru",
        include_str!("../../docs/guide/design.ru.md"),
    ),
    ("guide/editing", include_str!("../../docs/guide/editing.md")),
    (
        "guide/editing.ru",
        include_str!("../../docs/guide/editing.ru.md"),
    ),
    ("guide/help", include_str!("../../docs/guide/help.md")),
    ("guide/help.ru", include_str!("../../docs/guide/help.ru.md")),
    (
        "guide/operations",
        include_str!("../../docs/guide/operations.md"),
    ),
    (
        "guide/operations.ru",
        include_str!("../../docs/guide/operations.ru.md"),
    ),
    ("guide/release", include_str!("../../docs/guide/release.md")),
    (
        "guide/release.ru",
        include_str!("../../docs/guide/release.ru.md"),
    ),
    ("guide/review", include_str!("../../docs/guide/review.md")),
    (
        "guide/review.ru",
        include_str!("../../docs/guide/review.ru.md"),
    ),
    (
        "guide/visitors",
        include_str!("../../docs/guide/visitors.md"),
    ),
    (
        "guide/visitors.ru",
        include_str!("../../docs/guide/visitors.ru.md"),
    ),
    ("load-104", include_str!("../../docs/load-104.md")),
    ("media", include_str!("../../docs/media.md")),
    ("migration", include_str!("../../docs/migration.md")),
    (
        "migration-fixture",
        include_str!("../../docs/migration-fixture.md"),
    ),
    (
        "workflow-review",
        include_str!("../../docs/workflow-review.md"),
    ),
    ("operations", include_str!("../../docs/operations.md")),
    (
        "product-parity",
        include_str!("../../docs/product-parity.md"),
    ),
    ("queries", include_str!("../../docs/queries.md")),
    ("readiness", include_str!("../../docs/readiness.md")),
    ("readiness.ru", include_str!("../../docs/readiness.ru.md")),
    ("review-105", include_str!("../../docs/review-105.md")),
    ("review-120", include_str!("../../docs/review-120.md")),
    ("review-135", include_str!("../../docs/review-135.md")),
    ("review-150", include_str!("../../docs/review-150.md")),
    ("review-180", include_str!("../../docs/review-180.md")),
    ("review-300", include_str!("../../docs/review-300.md")),
    ("review-330", include_str!("../../docs/review-330.md")),
    ("review-345", include_str!("../../docs/review-345.md")),
    ("review-360", include_str!("../../docs/review-360.md")),
    ("review-375", include_str!("../../docs/review-375.md")),
    ("review-75", include_str!("../../docs/review-75.md")),
    ("review-90", include_str!("../../docs/review-90.md")),
    ("scaling", include_str!("../../docs/scaling.md")),
    ("seo", include_str!("../../docs/seo.md")),
    ("site-code", include_str!("../../docs/site-code.md")),
    ("staff", include_str!("../../docs/staff.md")),
    ("storage", include_str!("../../docs/storage.md")),
    ("studio", include_str!("../../docs/studio.md")),
    ("table", include_str!("../../docs/table.md")),
    ("tags", include_str!("../../docs/tags.md")),
    ("tree-next", include_str!("../../docs/tree-next.md")),
    ("tree", include_str!("../../docs/tree.md")),
    ("walks", include_str!("../../docs/walks.md")),
];
pub(super) const EXAMPLES: [(&str, &str); 3] = [
    ("club", include_str!("../../examples/club.json")),
    ("studio", include_str!("../../examples/studio.json")),
    ("walks", include_str!("../../examples/walks.json")),
];
pub(super) fn run(n: &str, a: &V) -> Result<V> {
    if n == "examples.list" {
        return Ok(json!(EXAMPLES.map(|x| x.0)));
    }
    if n == "examples.show" {
        return Ok(serde_json::from_str(
            EXAMPLES
                .iter()
                .find(|x| a["name"] == x.0)
                .context("Unknown example")?
                .1,
        )?);
    }
    let limit = a["limit"].as_u64().context("Limit")? as usize;
    if n == "docs.show" {
        ensure!((1..=300).contains(&limit), "Use 1..300");
        let offset = a["offset"].as_u64().context("Offset")? as usize;
        let doc = DOCS
            .iter()
            .find(|d| a["name"] == d.0)
            .context("Unknown document")?
            .1;
        return Ok(
            json!({"total":doc.lines().count(),"text":doc.lines().skip(offset).take(limit).collect::<Vec<_>>().join("\n")}),
        );
    }
    let q = string(a, "query")?.trim().to_lowercase();
    ensure!(
        !q.is_empty() && (1..=50).contains(&limit),
        "Query and limit 1..50 required"
    );
    let mut matches = vec![];
    for (name, doc) in DOCS {
        for (i, line) in doc.lines().enumerate() {
            let lower = line.to_lowercase();
            if let Some(pos) = lower.find(&q) {
                matches.push(json!({"line":i+1,"document":name,"excerpt":line.chars().skip(lower[..pos].chars().count().saturating_sub(70)).take(240).collect::<String>()}));
                if matches.len() == limit {
                    return Ok(json!(matches));
                }
            }
        }
    }
    Ok(json!(matches))
}
