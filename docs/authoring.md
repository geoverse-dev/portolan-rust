# Authoring

`CatalogGraph::from_value` imports the language-neutral graph with spec_version, documents (key, document, parent_key, relation, link_title), and documentation (owner_key, key, rel, content, media_type). `CatalogBuilder` creates a root; `CatalogEditor::new(&graph)` clones it and supports field, asset, document and documentation edits. `build()` returns a snapshot.

`WritePlanner::plan` requires one connected, acyclic graph rooted at
`catalog.json`. It replaces managed structural links from graph relationships.
It preserves other links, unknown fields, extensions, arrays, nulls, and
caller metadata. It adds the schema declaration, sorts output keys, and
deduplicates links. The default `arbitrary-precision` feature also preserves
large integer and high-precision decimal lexemes through planning.

Every Catalog and Collection must own sibling `README.md` and `AGENTS.md`
documentation entries. Their relations must be `describedby` and `agents`,
and their media type must be `text/markdown`. `README.md` must be nonempty and
contain a Markdown heading. The planner replaces matching stale documentation
links with these canonical links. These checks implement Write Profile v1.3;
they do not replace Rashid's normative validation.

Explicit `prior_managed_keys` are destination-relative keys; `key_prefix`
applies to new outputs. No destination scanning. `DELETE` only applies to
explicitly supplied keys. Never include asset keys in prior managed metadata.
Plan ordering is deterministic, not transactional publication order. The
caller owns safe materialization, locking, and recovery. Preflight is not
normative validation.
