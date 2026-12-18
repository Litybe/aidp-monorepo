use super::ResourceHolder;
use serde::Serialize;

/// State of one resource after a change, the payload of `unity.lock_changed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub resource: String,
    pub held: bool,
    pub holder: Option<ResourceHolder>,
    pub waiting: Vec<String>,
    /// True when the change freed the resource: waiters should be woken.
    #[serde(skip)]
    pub released: bool,
}
