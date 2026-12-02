#![forbid(unsafe_code)]
#[cfg(all(target_arch = "wasm32", feature = "http"))]
compile_error!("the blocking http feature is not supported on wasm32 targets");
pub mod authoring;
pub mod catalog;
pub mod error;
pub mod validation;
pub use authoring::*;
pub use catalog::*;
pub use error::{Error, Result};
pub use serde_json::{Map, Value};
pub use validation::*;
pub type JsonObject = Map<String, Value>;
