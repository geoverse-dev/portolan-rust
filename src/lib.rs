#![forbid(unsafe_code)]
pub mod authoring;
pub mod catalog;
pub mod error;
pub use authoring::*;
pub use catalog::*;
pub use error::{Error, Result};
pub use serde_json::{Value, Map};
pub type JsonObject = Map<String, Value>;
