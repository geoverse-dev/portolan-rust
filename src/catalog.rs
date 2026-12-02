use crate::{Error, JsonObject, Result, Value};
use std::collections::HashSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use url::Url;
#[derive(Debug, Clone)]
pub struct Resource {
    pub uri: Url,
    pub bytes: Vec<u8>,
}
pub trait Transport {
    fn read(&self, uri: &Url) -> Result<Resource>;
}
#[cfg(not(target_arch = "wasm32"))]
pub struct FileTransport;
#[cfg(not(target_arch = "wasm32"))]
impl Transport for FileTransport {
    fn read(&self, uri: &Url) -> Result<Resource> {
        let path = uri
            .to_file_path()
            .map_err(|_| Error::new("UNSUPPORTED_PROTOCOL", "expected file URI"))?;
        let bytes = std::fs::read(path).map_err(|e| {
            Error::new(
                if e.kind() == std::io::ErrorKind::NotFound {
                    "NOT_FOUND"
                } else {
                    "READ_ERROR"
                },
                e.to_string(),
            )
        })?;
        Ok(Resource {
            uri: uri.clone(),
            bytes,
        })
    }
}
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
pub struct HttpTransport {
    client: reqwest::blocking::Client,
}
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
impl HttpTransport {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::limited(10))
                .build()
                .map_err(|e| Error::new("READ_ERROR", e.to_string()))?,
        })
    }
}
#[cfg(all(feature = "http", not(target_arch = "wasm32")))]
impl Transport for HttpTransport {
    fn read(&self, uri: &Url) -> Result<Resource> {
        if uri.scheme() == "file" {
            return FileTransport.read(uri);
        }
        if !matches!(uri.scheme(), "http" | "https") {
            return Err(Error::new("UNSUPPORTED_PROTOCOL", "unsupported scheme"));
        }
        let r = self
            .client
            .get(uri.clone())
            .send()
            .map_err(|e| Error::new("READ_ERROR", e.to_string()))?;
        if !r.status().is_success() {
            return Err(Error::new(
                if r.status().as_u16() == 404 {
                    "NOT_FOUND"
                } else {
                    "READ_ERROR"
                },
                r.status().to_string(),
            ));
        }
        let uri = r.url().clone();
        let bytes = r
            .bytes()
            .map_err(|e| Error::new("READ_ERROR", e.to_string()))?
            .to_vec();
        Ok(Resource { uri, bytes })
    }
}
pub fn resolve_href(base: &Url, href: &str) -> Result<Url> {
    base.join(href)
        .map_err(|e| Error::new("READ_ERROR", e.to_string()))
}
#[derive(Debug, Clone)]
pub struct Link {
    pub rel: String,
    pub href: String,
    pub resolved_href: Url,
    pub raw: JsonObject,
}
#[derive(Debug, Clone)]
pub struct Asset {
    pub key: String,
    pub href: String,
    pub resolved_href: Url,
    pub raw: JsonObject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraversalMode {
    Strict,
    Tolerant,
}

#[derive(Debug, Clone)]
pub struct TraversalOptions {
    pub mode: TraversalMode,
    pub max_depth: usize,
    pub max_documents: usize,
    allowed_schemes: HashSet<String>,
}

impl TraversalOptions {
    pub fn strict() -> Self {
        Self {
            mode: TraversalMode::Strict,
            max_depth: usize::MAX,
            max_documents: usize::MAX,
            allowed_schemes: HashSet::new(),
        }
    }

    pub fn tolerant() -> Self {
        Self {
            mode: TraversalMode::Tolerant,
            max_depth: 256,
            max_documents: 10_000,
            allowed_schemes: HashSet::new(),
        }
    }

    pub fn with_max_depth(mut self, value: usize) -> Self {
        self.max_depth = value;
        self
    }

    pub fn with_max_documents(mut self, value: usize) -> Self {
        self.max_documents = value;
        self
    }

    pub fn with_allowed_schemes<I, S>(mut self, values: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed_schemes = values.into_iter().map(Into::into).collect();
        self
    }

    fn allows(&self, uri: &Url) -> bool {
        self.allowed_schemes.is_empty() || self.allowed_schemes.contains(uri.scheme())
    }
}

impl Default for TraversalOptions {
    fn default() -> Self {
        Self::strict()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraversalDiagnostic {
    pub code: &'static str,
    pub reference: String,
    pub parent_reference: String,
    pub operation: &'static str,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct TraversalReport<T> {
    pub values: Vec<T>,
    pub diagnostics: Vec<TraversalDiagnostic>,
    pub complete: bool,
}

fn safe_reference(uri: &Url) -> String {
    let mut safe = uri.clone();
    let _ = safe.set_username("");
    let _ = safe.set_password(None);
    safe.set_query(None);
    safe.set_fragment(None);
    safe.to_string()
}

fn diagnostic(
    code: &'static str,
    reference: &Url,
    parent: &Url,
    operation: &'static str,
) -> TraversalDiagnostic {
    let message = match code {
        "INVALID_JSON" => "Linked document contains invalid JSON",
        "NOT_FOUND" => "Linked document was not found",
        "TRAVERSAL_LIMIT" => "Traversal limit was reached",
        "UNSUPPORTED_PROTOCOL" => "Linked document uses an unsupported protocol",
        "UNEXPECTED_DOCUMENT_TYPE" => "Linked child has an unexpected document type",
        _ => "Linked document could not be read",
    };
    TraversalDiagnostic {
        code,
        reference: safe_reference(reference),
        parent_reference: safe_reference(parent),
        operation,
        message: message.into(),
    }
}
#[derive(Debug, Clone)]
pub struct StacDocument {
    pub uri: Url,
    pub data: JsonObject,
}
impl StacDocument {
    pub fn open(uri: &Url, transport: &dyn Transport) -> Result<Self> {
        let r = transport.read(uri)?;
        Self::from_bytes(&r.uri, &r.bytes)
    }
    pub fn from_bytes(uri: &Url, bytes: &[u8]) -> Result<Self> {
        let data: JsonObject =
            serde_json::from_slice(bytes).map_err(|e| Error::new("INVALID_JSON", e.to_string()))?;
        Ok(Self {
            uri: uri.clone(),
            data,
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_path(path: &Path) -> Result<Self> {
        let path = if path.is_dir() {
            path.join("catalog.json")
        } else {
            path.to_path_buf()
        };
        let path =
            std::path::absolute(path).map_err(|e| Error::new("READ_ERROR", e.to_string()))?;
        let uri =
            Url::from_file_path(path).map_err(|_| Error::new("READ_ERROR", "invalid path"))?;
        Self::open(&uri, &FileTransport)
    }
    pub fn id(&self) -> Option<&str> {
        self.data.get("id")?.as_str()
    }
    pub fn document_type(&self) -> Option<&str> {
        self.data.get("type")?.as_str()
    }
    pub fn title(&self) -> Option<&str> {
        self.data.get("title")?.as_str()
    }
    pub fn description(&self) -> Option<&str> {
        self.data.get("description")?.as_str()
    }
    pub fn links(&self) -> Result<Vec<Link>> {
        let mut out = vec![];
        if let Some(a) = self.data.get("links") {
            for v in a
                .as_array()
                .ok_or_else(|| Error::new("READ_ERROR", "invalid links"))?
            {
                let raw = v
                    .as_object()
                    .ok_or_else(|| Error::new("READ_ERROR", "invalid link"))?
                    .clone();
                let href = v["href"]
                    .as_str()
                    .ok_or_else(|| Error::new("READ_ERROR", "missing href"))?
                    .to_string();
                let rel = v["rel"]
                    .as_str()
                    .ok_or_else(|| Error::new("READ_ERROR", "missing rel"))?
                    .to_string();
                out.push(Link {
                    rel,
                    resolved_href: resolve_href(&self.uri, &href)?,
                    href,
                    raw,
                });
            }
        }
        Ok(out)
    }
    pub fn assets(&self) -> Result<Vec<Asset>> {
        let mut out = vec![];
        if let Some(a) = self.data.get("assets") {
            for (key, v) in a
                .as_object()
                .ok_or_else(|| Error::new("READ_ERROR", "invalid assets"))?
            {
                let raw = v
                    .as_object()
                    .ok_or_else(|| Error::new("READ_ERROR", "invalid asset"))?
                    .clone();
                let href = v["href"]
                    .as_str()
                    .ok_or_else(|| Error::new("READ_ERROR", "missing href"))?
                    .to_string();
                out.push(Asset {
                    key: key.clone(),
                    resolved_href: resolve_href(&self.uri, &href)?,
                    href,
                    raw,
                });
            }
        }
        Ok(out)
    }
    pub fn linked(&self, rel: &str, t: &dyn Transport) -> Result<Vec<Self>> {
        self.links()?
            .iter()
            .filter(|l| l.rel == rel)
            .map(|l| Self::open(&l.resolved_href, t))
            .collect()
    }
    pub fn children(&self, t: &dyn Transport) -> Result<Vec<Self>> {
        self.linked("child", t)
    }
    pub fn items(&self, t: &dyn Transport) -> Result<Vec<Self>> {
        self.linked("item", t)
    }
    pub fn collections(&self, t: &dyn Transport) -> Result<Vec<Self>> {
        self.walk(t, false)
    }
    pub fn collections_with(
        &self,
        t: &dyn Transport,
        options: &TraversalOptions,
    ) -> Result<TraversalReport<Self>> {
        if options.mode == TraversalMode::Strict {
            return Ok(TraversalReport {
                values: self.collections(t)?,
                diagnostics: vec![],
                complete: true,
            });
        }
        let mut seen = HashSet::from([self.uri.clone()]);
        let mut values = vec![];
        let mut diagnostics = vec![];
        self.walk_collections_tolerant(t, options, 0, &mut seen, &mut values, &mut diagnostics)?;
        Ok(TraversalReport {
            values,
            complete: diagnostics.is_empty(),
            diagnostics,
        })
    }

    fn walk_collections_tolerant(
        &self,
        t: &dyn Transport,
        options: &TraversalOptions,
        depth: usize,
        seen: &mut HashSet<Url>,
        values: &mut Vec<Self>,
        diagnostics: &mut Vec<TraversalDiagnostic>,
    ) -> Result<()> {
        for link in self.links()?.into_iter().filter(|link| link.rel == "child") {
            let target = link.resolved_href;
            if seen.contains(&target) {
                continue;
            }
            if !options.allows(&target) {
                diagnostics.push(diagnostic(
                    "UNSUPPORTED_PROTOCOL",
                    &target,
                    &self.uri,
                    "read_child",
                ));
                continue;
            }
            if depth >= options.max_depth || seen.len() >= options.max_documents {
                diagnostics.push(diagnostic(
                    "TRAVERSAL_LIMIT",
                    &target,
                    &self.uri,
                    "read_child",
                ));
                continue;
            }
            seen.insert(target.clone());
            let child = match Self::open(&target, t) {
                Ok(child) => child,
                Err(error) => {
                    let code = match error.code {
                        "INVALID_JSON" => "INVALID_JSON",
                        "NOT_FOUND" => "NOT_FOUND",
                        "UNSUPPORTED_PROTOCOL" => "UNSUPPORTED_PROTOCOL",
                        _ => "READ_ERROR",
                    };
                    diagnostics.push(diagnostic(code, &target, &self.uri, "read_child"));
                    continue;
                }
            };
            seen.insert(child.uri.clone());
            match child.document_type() {
                Some("Collection") => values.push(child),
                Some("Catalog") => child.walk_collections_tolerant(
                    t,
                    options,
                    depth + 1,
                    seen,
                    values,
                    diagnostics,
                )?,
                _ => diagnostics.push(diagnostic(
                    "UNEXPECTED_DOCUMENT_TYPE",
                    &child.uri,
                    &self.uri,
                    "read_child",
                )),
            }
        }
        Ok(())
    }
    pub fn items_recursive(&self, t: &dyn Transport) -> Result<Vec<Self>> {
        self.walk(t, true)
    }
    pub fn items_recursive_with(
        &self,
        t: &dyn Transport,
        options: &TraversalOptions,
    ) -> Result<TraversalReport<Self>> {
        if options.mode == TraversalMode::Strict {
            return Ok(TraversalReport {
                values: self.items_recursive(t)?,
                diagnostics: vec![],
                complete: true,
            });
        }
        let mut seen = HashSet::from([self.uri.clone()]);
        let mut values = vec![];
        let mut diagnostics = vec![];
        self.walk_items_tolerant(t, options, 0, &mut seen, &mut values, &mut diagnostics)?;
        Ok(TraversalReport {
            values,
            complete: diagnostics.is_empty(),
            diagnostics,
        })
    }

    fn walk_items_tolerant(
        &self,
        t: &dyn Transport,
        options: &TraversalOptions,
        depth: usize,
        seen: &mut HashSet<Url>,
        values: &mut Vec<Self>,
        diagnostics: &mut Vec<TraversalDiagnostic>,
    ) -> Result<()> {
        let links = self.links()?;
        for link in links.iter().filter(|link| link.rel == "item") {
            let target = &link.resolved_href;
            if seen.contains(target) {
                continue;
            }
            if !options.allows(target) {
                diagnostics.push(diagnostic(
                    "UNSUPPORTED_PROTOCOL",
                    target,
                    &self.uri,
                    "read_item",
                ));
                continue;
            }
            if seen.len() >= options.max_documents {
                diagnostics.push(diagnostic(
                    "TRAVERSAL_LIMIT",
                    target,
                    &self.uri,
                    "read_item",
                ));
                continue;
            }
            seen.insert(target.clone());
            match Self::open(target, t) {
                Ok(item) if item.document_type() == Some("Feature") => {
                    seen.insert(item.uri.clone());
                    values.push(item);
                }
                Ok(document) => diagnostics.push(diagnostic(
                    "UNEXPECTED_DOCUMENT_TYPE",
                    &document.uri,
                    &self.uri,
                    "read_item",
                )),
                Err(error) => {
                    let code = match error.code {
                        "INVALID_JSON" => "INVALID_JSON",
                        "NOT_FOUND" => "NOT_FOUND",
                        "UNSUPPORTED_PROTOCOL" => "UNSUPPORTED_PROTOCOL",
                        _ => "READ_ERROR",
                    };
                    diagnostics.push(diagnostic(code, target, &self.uri, "read_item"));
                }
            }
        }
        for link in links.iter().filter(|link| link.rel == "child") {
            let target = &link.resolved_href;
            if seen.contains(target) {
                continue;
            }
            if !options.allows(target) {
                diagnostics.push(diagnostic(
                    "UNSUPPORTED_PROTOCOL",
                    target,
                    &self.uri,
                    "read_child",
                ));
                continue;
            }
            if depth >= options.max_depth || seen.len() >= options.max_documents {
                diagnostics.push(diagnostic(
                    "TRAVERSAL_LIMIT",
                    target,
                    &self.uri,
                    "read_child",
                ));
                continue;
            }
            seen.insert(target.clone());
            let child = match Self::open(target, t) {
                Ok(child) => child,
                Err(error) => {
                    let code = match error.code {
                        "INVALID_JSON" => "INVALID_JSON",
                        "NOT_FOUND" => "NOT_FOUND",
                        "UNSUPPORTED_PROTOCOL" => "UNSUPPORTED_PROTOCOL",
                        _ => "READ_ERROR",
                    };
                    diagnostics.push(diagnostic(code, target, &self.uri, "read_child"));
                    continue;
                }
            };
            seen.insert(child.uri.clone());
            if child.document_type() == Some("Catalog") {
                child.walk_items_tolerant(t, options, depth + 1, seen, values, diagnostics)?;
            }
        }
        Ok(())
    }
    fn walk(&self, t: &dyn Transport, items: bool) -> Result<Vec<Self>> {
        let mut seen = HashSet::new();
        let mut pending = vec![self.clone()];
        let mut out = vec![];
        while let Some(d) = pending.pop() {
            if !seen.insert(d.uri.clone()) {
                continue;
            }
            if items {
                out.extend(d.items(t)?);
            }
            let mut children = d.children(t)?;
            children.reverse();
            for c in children {
                match c.document_type() {
                    Some("Catalog") => pending.push(c),
                    Some("Collection") if !items => out.push(c),
                    _ => {}
                }
            }
        }
        Ok(out)
    }
}
macro_rules! typed {
    ($name:ident,$kind:literal) => {
        #[derive(Debug, Clone)]
        pub struct $name(pub StacDocument);
        impl $name {
            pub fn open(uri: &Url, t: &dyn Transport) -> Result<Self> {
                Self::try_from(StacDocument::open(uri, t)?)
            }
            #[cfg(not(target_arch = "wasm32"))]
            pub fn open_path(path: &Path) -> Result<Self> {
                Self::try_from(StacDocument::open_path(path)?)
            }
        }
        impl TryFrom<StacDocument> for $name {
            type Error = Error;
            fn try_from(d: StacDocument) -> Result<Self> {
                if d.document_type() == Some($kind) {
                    Ok(Self(d))
                } else {
                    Err(Error::new("READ_ERROR", "unexpected document type"))
                }
            }
        }
        impl std::ops::Deref for $name {
            type Target = StacDocument;
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }
    };
}
typed!(Catalog, "Catalog");
typed!(Collection, "Collection");
typed!(Item, "Feature");
pub fn is_stac_metadata(d: &Value) -> bool {
    matches!(
        d.get("type").and_then(Value::as_str),
        Some("Catalog" | "Collection" | "Feature")
    )
}
