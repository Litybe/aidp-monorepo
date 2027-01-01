//! A GitHub user, bot, team or commit signature.

use serde::Deserialize;

/// A GitHub user, bot, team or commit signature.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WireActor {
    #[serde(deserialize_with = "crate::lenient::value")]
    pub login: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub name: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub slug: Option<String>,
    #[serde(rename = "__typename", deserialize_with = "crate::lenient::value")]
    pub typename: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub user: Option<Box<WireActor>>,
}
