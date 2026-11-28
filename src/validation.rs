use crate::{Catalog, Error, Result, Transport, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub code: &'static str,
    pub severity: ValidationSeverity,
    pub path: String,
    pub message: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataValidationResult {
    pub spec_version: Option<String>,
    pub findings: Vec<ValidationFinding>,
    pub checked_scopes: BTreeSet<&'static str>,
    pub unchecked_scopes: BTreeSet<&'static str>,
}

impl MetadataValidationResult {
    pub fn is_valid(&self) -> bool {
        !self
            .findings
            .iter()
            .any(|finding| finding.severity == ValidationSeverity::Error)
    }
}

pub fn validate_metadata(
    catalog: &Catalog,
    transport: &dyn Transport,
) -> Result<MetadataValidationResult> {
    let declared = catalog
        .data
        .get("stac_extensions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find_map(profile_version);
    if declared.is_some_and(|version| !matches!(version, "0.2.0" | "0.3.0")) {
        return Err(Error::new(
            "UNSUPPORTED_PROFILE",
            "unsupported Portolan profile",
        ));
    }

    let mut findings = Vec::new();
    if declared.is_none() {
        findings.push(finding(
            "PTL-CNF-001",
            ValidationSeverity::Error,
            "catalog.stac_extensions".into(),
            "a Portolan profile declaration is required",
        ));
    }

    let mut documents = vec![catalog.0.clone()];
    documents.extend(catalog.collections(transport)?);
    for document in documents {
        if document.title().is_none_or(str::is_empty) {
            findings.push(finding(
                "PTL-TTL-001",
                ValidationSeverity::Error,
                format!("{}.title", document.uri),
                "a title is required",
            ));
        }
        for asset in document.assets()? {
            if !asset.href.starts_with("https://") {
                let severity = if declared == Some("0.3.0") && has_https_alternate(&asset.raw) {
                    ValidationSeverity::Warning
                } else {
                    ValidationSeverity::Error
                };
                findings.push(finding(
                    "PTL-AST-002",
                    severity,
                    format!("{}.assets.{}.href", document.uri, asset.key),
                    "an absolute asset HREF must use HTTPS",
                ));
            }
        }
    }

    Ok(MetadataValidationResult {
        spec_version: declared.map(str::to_string),
        findings,
        checked_scopes: BTreeSet::from([
            "json-structure",
            "stac-core-metadata",
            "portolan-metadata",
            "portolan-structure",
        ]),
        unchecked_scopes: BTreeSet::from(["asset-bytes", "live-hosting"]),
    })
}

fn profile_version(value: &str) -> Option<&str> {
    value
        .strip_prefix("https://schemas.portolan-sdi.org/portolan/v")?
        .strip_suffix("/schema.json")
}

fn has_https_alternate(asset: &crate::JsonObject) -> bool {
    asset
        .get("alternate")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|values| values.values())
        .filter_map(Value::as_object)
        .filter_map(|value| value.get("href"))
        .filter_map(Value::as_str)
        .any(|href| href.starts_with("https://"))
}

fn finding(
    code: &'static str,
    severity: ValidationSeverity,
    path: String,
    message: &'static str,
) -> ValidationFinding {
    ValidationFinding {
        code,
        severity,
        path,
        message,
    }
}
