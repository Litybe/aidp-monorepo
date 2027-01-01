use crate::lenient_body::lenient;
use serde::Deserialize;

/// What the doctor reads of a `bug-create` output; a mistyped field reads as absent.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct BugReading {
    #[serde(deserialize_with = "lenient")]
    pub capped: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    pub number: Option<u64>,
}
