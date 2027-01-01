//! A label of an issue as GitHub spells it.

use serde::de::IgnoredAny;
use serde::Deserialize;

/// A bare name, an object with a name, or anything else, which names no label.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum WireLabel {
    Bare(String),
    Named { name: String },
    Other(IgnoredAny),
}
