use crate::lenient_body::lenient;
use serde::Deserialize;

/// What the doctor reads of a `bug-rearm` output; a mistyped field reads as absent.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct RearmReading {
    #[serde(deserialize_with = "lenient")]
    pub rearmed: Option<bool>,
}
