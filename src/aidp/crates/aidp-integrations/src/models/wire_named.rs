//! A GitHub object read for its name alone.

use serde::Deserialize;

/// A GitHub object read for its name alone.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireNamed {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub name: Option<String>,
}
