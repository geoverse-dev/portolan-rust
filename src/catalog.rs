use crate::{Error, JsonObject, Result, Value};
use std::{collections::HashSet, path::Path};
use url::Url;
#[derive(Debug, Clone)]
pub struct Resource {
    pub uri: Url,
    pub bytes: Vec<u8>,
}
pub trait Transport {
    fn read(&self, uri: &Url) -> Result<Resource>;
}
pub struct FileTransport;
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
#[cfg(feature = "http")]
pub struct HttpTransport {
    client: reqwest::blocking::Client,
}
#[cfg(feature = "http")]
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
#[cfg(feature = "http")]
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
#[derive(Debug, Clone)]
pub struct StacDocument {
    pub uri: Url,
    pub data: JsonObject,
}
impl StacDocument {
    pub fn open(uri: &Url, transport: &dyn Transport) -> Result<Self> {
        let r = transport.read(uri)?;
        let data: JsonObject = serde_json::from_slice(&r.bytes)
            .map_err(|e| Error::new("INVALID_JSON", e.to_string()))?;
        Ok(Self { uri: r.uri, data })
    }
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
    pub fn items_recursive(&self, t: &dyn Transport) -> Result<Vec<Self>> {
        self.walk(t, true)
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
