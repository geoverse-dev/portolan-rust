use crate::{Error, JsonObject, Result, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
pub const SPEC_VERSION: &str = "0.3.0";
pub const SCHEMA_URI: &str = "https://schemas.portolan-sdi.org/portolan/v0.3.0/schema.json";
fn child() -> String {
    "child".into()
}
fn markdown() -> String {
    "text/markdown".into()
}
fn err(code: &'static str, message: &str) -> Error {
    Error::new(code, message)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedDocument {
    pub key: String,
    pub document: JsonObject,
    #[serde(default)]
    pub parent_key: Option<String>,
    #[serde(default = "child")]
    pub relation: String,
    #[serde(default)]
    pub link_title: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentationEntry {
    pub owner_key: String,
    pub key: String,
    #[serde(rename = "rel")]
    pub relation: String,
    pub content: String,
    #[serde(default = "markdown")]
    pub media_type: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogGraph {
    pub spec_version: String,
    pub documents: Vec<ManagedDocument>,
    #[serde(default)]
    pub documentation: Vec<DocumentationEntry>,
}
impl CatalogGraph {
    pub fn from_value(value: Value) -> Result<Self> {
        serde_json::from_value(value).map_err(|e| Error::new("INVALID_REQUEST", e.to_string()))
    }
}
pub struct CatalogBuilder {
    graph: CatalogGraph,
}
impl CatalogBuilder {
    pub fn new(id: &str, spec_version: &str) -> Self {
        Self {
            graph: CatalogGraph {
                spec_version: spec_version.into(),
                documents: vec![ManagedDocument {
                    key: "catalog.json".into(),
                    document: json!({"type":"Catalog","stac_version":"1.1.0","id":id})
                        .as_object()
                        .unwrap()
                        .clone(),
                    parent_key: None,
                    relation: child(),
                    link_title: None,
                }],
                documentation: vec![],
            },
        }
    }
    pub fn title(mut self, value: &str) -> Self {
        self.graph.documents[0]
            .document
            .insert("title".into(), json!(value));
        self
    }
    pub fn description(mut self, value: &str) -> Self {
        self.graph.documents[0]
            .document
            .insert("description".into(), json!(value));
        self
    }
    pub fn extra_fields(mut self, fields: JsonObject) -> Self {
        self.graph.documents[0].document.extend(fields);
        self
    }
    pub fn build(self) -> CatalogGraph {
        self.graph
    }
}
pub struct CatalogEditor {
    graph: CatalogGraph,
}
impl CatalogEditor {
    pub fn new(graph: &CatalogGraph) -> Self {
        Self {
            graph: graph.clone(),
        }
    }
    fn document(&mut self, key: &str) -> Result<&mut ManagedDocument> {
        self.graph
            .documents
            .iter_mut()
            .find(|d| d.key == key)
            .ok_or_else(|| err("INVALID_REQUEST", "unknown document"))
    }
    pub fn set_field(&mut self, key: &str, field: &str, value: Value) -> Result<&mut Self> {
        self.document(key)?.document.insert(field.into(), value);
        Ok(self)
    }
    pub fn add_document(&mut self, entry: ManagedDocument) -> Result<&mut Self> {
        if self.graph.documents.iter().any(|d| d.key == entry.key)
            || self.graph.documentation.iter().any(|d| d.key == entry.key)
        {
            return Err(err("DUPLICATE_OUTPUT_KEY", "duplicate key"));
        }
        self.graph.documents.push(entry);
        Ok(self)
    }
    pub fn remove_document(&mut self, key: &str) -> Result<&mut Self> {
        if key == "catalog.json" {
            return Err(err("MISSING_REQUIRED_METADATA", "root required"));
        }
        self.document(key)?;
        let mut removed = BTreeSet::from([key.to_string()]);
        loop {
            let n = removed.len();
            for d in &self.graph.documents {
                if d.parent_key.as_ref().is_some_and(|p| removed.contains(p)) {
                    removed.insert(d.key.clone());
                }
            }
            if n == removed.len() {
                break;
            }
        }
        self.graph.documents.retain(|d| !removed.contains(&d.key));
        self.graph
            .documentation
            .retain(|d| !removed.contains(&d.owner_key));
        Ok(self)
    }
    pub fn set_documentation(&mut self, entry: DocumentationEntry) -> Result<&mut Self> {
        if !self
            .graph
            .documents
            .iter()
            .any(|d| d.key == entry.owner_key)
        {
            return Err(err("MISSING_REQUIRED_METADATA", "unknown owner"));
        }
        if self.graph.documents.iter().any(|d| d.key == entry.key) {
            return Err(err("DUPLICATE_OUTPUT_KEY", "duplicate key"));
        }
        self.graph.documentation.retain(|d| d.key != entry.key);
        self.graph.documentation.push(entry);
        Ok(self)
    }
    pub fn remove_documentation(&mut self, key: &str) -> Result<&mut Self> {
        let n = self.graph.documentation.len();
        self.graph.documentation.retain(|d| d.key != key);
        if n == self.graph.documentation.len() {
            return Err(err("INVALID_REQUEST", "unknown documentation"));
        }
        Ok(self)
    }
    pub fn set_asset(
        &mut self,
        key: &str,
        asset_key: &str,
        value: JsonObject,
    ) -> Result<&mut Self> {
        let d = self.document(key)?;
        let a = d.document.entry("assets").or_insert_with(|| json!({}));
        if a.is_null() {
            *a = json!({});
        }
        a.as_object_mut()
            .ok_or_else(|| err("WRITE_ERROR", "assets must be object"))?
            .insert(asset_key.into(), Value::Object(value));
        Ok(self)
    }
    pub fn remove_asset(&mut self, key: &str, asset_key: &str) -> Result<&mut Self> {
        self.document(key)?
            .document
            .get_mut("assets")
            .and_then(Value::as_object_mut)
            .and_then(|a| a.remove(asset_key))
            .ok_or_else(|| err("INVALID_REQUEST", "unknown asset"))?;
        Ok(self)
    }
    pub fn build(&self) -> CatalogGraph {
        self.graph.clone()
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    Put { key: String, content: Vec<u8> },
    Delete { key: String },
}
impl Operation {
    pub fn key(&self) -> &str {
        match self {
            Self::Put { key, .. } | Self::Delete { key } => key,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritePlan {
    pub spec_version: String,
    pub operations: Vec<Operation>,
}
#[derive(Default)]
pub struct PlanOptions {
    pub prior_managed_keys: Vec<String>,
    pub key_prefix: String,
}
pub struct WritePlanner;
fn safe(key: &str) -> bool {
    !key.is_empty()
        && !key.contains(['\\', ':', '\0'])
        && key.split('/').all(|p| !matches!(p, "" | "." | ".."))
}
fn relative(owner: &str, target: &str) -> String {
    let mut a: Vec<_> = owner.split('/').collect();
    a.pop();
    let b: Vec<_> = target.split('/').collect();
    let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = vec![".."; a.len() - n];
    out.extend_from_slice(&b[n..]);
    out.join("/")
}
fn link(rel: &str, href: &str, media: &str, title: Option<&str>) -> Value {
    let mut v = json!({"rel":rel,"href":href,"type":media});
    if let Some(t) = title {
        v["title"] = json!(t);
    }
    v
}
fn links(d: &mut JsonObject) -> Result<&mut Vec<Value>> {
    let v = d.entry("links").or_insert_with(|| json!([]));
    if v.is_null() {
        *v = json!([]);
    }
    let a = v
        .as_array_mut()
        .ok_or_else(|| err("WRITE_ERROR", "links must be array"))?;
    if a.iter().any(|v| !v.is_object()) {
        return Err(err("WRITE_ERROR", "links must be objects"));
    }
    Ok(a)
}
fn is_structural_relation(relation: &str) -> bool {
    matches!(
        relation,
        "self" | "root" | "parent" | "collection" | "child" | "item"
    )
}
fn validate_topology(documents: &[ManagedDocument]) -> Result<()> {
    let parents: BTreeMap<&str, Option<&str>> = documents
        .iter()
        .map(|document| (document.key.as_str(), document.parent_key.as_deref()))
        .collect();
    if parents.get("catalog.json") != Some(&None) {
        return Err(err("INVALID_REQUEST", "root must not have a parent"));
    }
    for document in documents {
        let mut current = document.key.as_str();
        let mut visited = BTreeSet::new();
        while current != "catalog.json" {
            if !visited.insert(current) {
                return Err(err("INVALID_REQUEST", "document parent cycle"));
            }
            current = parents
                .get(current)
                .and_then(|parent| *parent)
                .ok_or_else(|| err("INVALID_REQUEST", "document is disconnected from root"))?;
        }
    }
    Ok(())
}
fn title(d: &ManagedDocument) -> Option<&str> {
    d.link_title
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if d.document.get("type").and_then(Value::as_str) == Some("Feature") {
                d.document.get("properties")?.get("title")?.as_str()
            } else {
                d.document.get("title")?.as_str()
            }
        })
        .filter(|s| !s.is_empty())
}
fn has_markdown_title(content: &str) -> bool {
    content.lines().any(|line| {
        let hashes = line
            .chars()
            .take_while(|character| *character == '#')
            .count();
        (1..=6).contains(&hashes)
            && line
                .get(hashes..)
                .is_some_and(|rest| rest.starts_with(' ') && !rest.trim().is_empty())
    })
}
fn require_publication_documentation(graph: &CatalogGraph) -> Result<()> {
    for owner in &graph.documents {
        let document_type = owner.document.get("type").and_then(Value::as_str);
        if !matches!(document_type, Some("Catalog" | "Collection")) {
            continue;
        }
        let directory = owner
            .key
            .rsplit_once('/')
            .map_or("", |(directory, _)| directory);
        let key = |name: &str| {
            if directory.is_empty() {
                name.to_string()
            } else {
                format!("{directory}/{name}")
            }
        };
        let readme_key = key("README.md");
        let agents_key = key("AGENTS.md");
        let readme = graph
            .documentation
            .iter()
            .find(|entry| entry.owner_key == owner.key && entry.key == readme_key)
            .ok_or_else(|| err("MISSING_REQUIRED_METADATA", "README.md is required"))?;
        let agents = graph
            .documentation
            .iter()
            .find(|entry| entry.owner_key == owner.key && entry.key == agents_key)
            .ok_or_else(|| err("MISSING_REQUIRED_METADATA", "AGENTS.md is required"))?;
        if readme.relation != "describedby"
            || agents.relation != "agents"
            || readme.media_type != "text/markdown"
            || agents.media_type != "text/markdown"
            || !has_markdown_title(&readme.content)
        {
            return Err(err(
                "MISSING_REQUIRED_METADATA",
                "invalid publication documentation",
            ));
        }
    }
    Ok(())
}
pub fn serialize_document(d: &JsonObject) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(d).map_err(|e| Error::new("WRITE_ERROR", e.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}
impl WritePlanner {
    pub fn plan(graph: &CatalogGraph, options: &PlanOptions) -> Result<WritePlan> {
        if graph.spec_version != SPEC_VERSION {
            return Err(err("UNSUPPORTED_SPEC_VERSION", "only 0.3.0"));
        }
        let mut keys = BTreeSet::new();
        for k in graph
            .documents
            .iter()
            .map(|d| &d.key)
            .chain(graph.documentation.iter().map(|d| &d.key))
        {
            if !safe(k) {
                return Err(err("INVALID_OUTPUT_PATH", "unsafe key"));
            }
            if !keys.insert(k) {
                return Err(err("DUPLICATE_OUTPUT_KEY", "duplicate key"));
            }
        }
        if (!options.key_prefix.is_empty() && !safe(&options.key_prefix))
            || options.prior_managed_keys.iter().any(|k| !safe(k))
        {
            return Err(err("INVALID_OUTPUT_PATH", "unsafe option"));
        }
        let mut docs: BTreeMap<String, JsonObject> = graph
            .documents
            .iter()
            .map(|d| (d.key.clone(), d.document.clone()))
            .collect();
        if docs
            .get("catalog.json")
            .and_then(|d| d.get("type"))
            .and_then(Value::as_str)
            != Some("Catalog")
        {
            return Err(err("MISSING_REQUIRED_METADATA", "root required"));
        }
        if graph
            .documents
            .iter()
            .filter_map(|document| document.parent_key.as_ref())
            .any(|parent| !docs.contains_key(parent))
        {
            return Err(err("MISSING_REQUIRED_METADATA", "unknown parent"));
        }
        validate_topology(&graph.documents)?;
        for document in docs.values_mut() {
            let document_links = links(document)?;
            if document_links.iter().any(|link| {
                link.get("rel").and_then(Value::as_str).is_none()
                    || link.get("href").and_then(Value::as_str).is_none()
            }) {
                return Err(err("WRITE_ERROR", "link requires string rel and href"));
            }
            document_links.retain(|link| {
                link.get("rel")
                    .and_then(Value::as_str)
                    .is_none_or(|relation| !is_structural_relation(relation))
            });
        }
        for d in &graph.documents {
            let typ = d.document.get("type").and_then(Value::as_str).unwrap_or("");
            let mut required = vec!["type", "stac_version", "id"];
            match typ {
                "Catalog" | "Collection" => required.extend(["title", "description"]),
                "Feature" => required.extend(["collection", "properties"]),
                _ => return Err(err("MISSING_REQUIRED_METADATA", "unknown type")),
            }
            if required.iter().any(|k| {
                d.document
                    .get(*k)
                    .is_none_or(|v| v.is_null() || v.as_str() == Some(""))
            }) {
                return Err(err("MISSING_REQUIRED_METADATA", "required field missing"));
            }
            if !matches!(d.relation.as_str(), "child" | "item") {
                return Err(err("INVALID_REQUEST", "invalid relation"));
            }
            if d.parent_key.as_ref().is_some_and(|p| !docs.contains_key(p)) {
                return Err(err("MISSING_REQUIRED_METADATA", "unknown parent"));
            }
            let obj = docs.get_mut(&d.key).unwrap();
            let mut ext = obj
                .get("stac_extensions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if !ext.contains(&json!(SCHEMA_URI)) {
                ext.push(json!(SCHEMA_URI));
            }
            obj.insert("stac_extensions".into(), json!(ext));
            let ls = links(obj)?;
            ls.push(link(
                "self",
                d.key.rsplit('/').next().unwrap(),
                "application/json",
                None,
            ));
            ls.push(link(
                "root",
                &relative(&d.key, "catalog.json"),
                "application/json",
                None,
            ));
            if let Some(p) = &d.parent_key {
                ls.push(link(
                    "parent",
                    &relative(&d.key, p),
                    "application/json",
                    None,
                ));
                let parent_collection = docs
                    .get(p)
                    .and_then(|o| o.get("type"))
                    .and_then(Value::as_str)
                    == Some("Collection");
                if typ == "Feature" && parent_collection {
                    links(docs.get_mut(&d.key).unwrap())?.push(link(
                        "collection",
                        &relative(&d.key, p),
                        "application/json",
                        None,
                    ));
                }
                let t = title(d)
                    .ok_or_else(|| err("MISSING_REQUIRED_METADATA", "link title required"))?;
                links(docs.get_mut(p).unwrap())?.push(link(
                    &d.relation,
                    &relative(p, &d.key),
                    if d.relation == "item" {
                        "application/geo+json"
                    } else {
                        "application/json"
                    },
                    Some(t),
                ));
            }
        }
        require_publication_documentation(graph)?;
        for d in &graph.documentation {
            let owner = docs
                .get_mut(&d.owner_key)
                .ok_or_else(|| err("MISSING_REQUIRED_METADATA", "unknown documentation owner"))?;
            let href = relative(&d.owner_key, &d.key);
            links(owner)?.retain(|value| {
                value.get("rel").and_then(Value::as_str) != Some(&d.relation)
                    || value.get("href").and_then(Value::as_str) != Some(&href)
            });
            links(owner)?.push(link(&d.relation, &href, &d.media_type, None));
        }
        let prefix = |k: &str| {
            if options.key_prefix.is_empty() {
                k.to_string()
            } else {
                format!("{}/{}", options.key_prefix, k)
            }
        };
        let mut ops = BTreeMap::new();
        for (k, mut d) in docs {
            let mut unique = BTreeMap::new();
            for l in links(&mut d)?.drain(..) {
                let rel = l["rel"]
                    .as_str()
                    .ok_or_else(|| err("WRITE_ERROR", "missing rel"))?;
                let href = l["href"]
                    .as_str()
                    .ok_or_else(|| err("WRITE_ERROR", "missing href"))?;
                unique
                    .entry((rel.to_string(), href.to_string()))
                    .or_insert(l);
            }
            d.insert(
                "links".into(),
                json!(unique.into_values().collect::<Vec<_>>()),
            );
            let key = prefix(&k);
            ops.insert(
                key.clone(),
                Operation::Put {
                    key,
                    content: serialize_document(&d)?,
                },
            );
        }
        for d in &graph.documentation {
            let key = prefix(&d.key);
            ops.insert(
                key.clone(),
                Operation::Put {
                    key,
                    content: d.content.as_bytes().to_vec(),
                },
            );
        }
        for key in &options.prior_managed_keys {
            ops.entry(key.clone())
                .or_insert_with(|| Operation::Delete { key: key.clone() });
        }
        Ok(WritePlan {
            spec_version: graph.spec_version.clone(),
            operations: ops.into_values().collect(),
        })
    }
}
