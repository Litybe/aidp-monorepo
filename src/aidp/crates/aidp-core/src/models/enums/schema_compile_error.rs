//! Why an embedded schema could not be compiled.

#[derive(Debug, thiserror::Error)]
pub enum SchemaCompileError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Compile(String),
}
