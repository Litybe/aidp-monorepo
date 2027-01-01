/// A word that names no workspace kind.
#[derive(Debug, thiserror::Error)]
#[error("unknown workspace kind {0:?}")]
pub struct UnknownWorkspaceKind(pub String);
