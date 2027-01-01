use super::lenient::lenient;
use serde::Deserialize;

/// The GitHub metadata a flow reads from a ticket snapshot.
#[derive(Deserialize, Default, Debug, Clone, PartialEq)]
pub struct GithubSnapshot {
    #[serde(default, deserialize_with = "lenient")]
    pub number: Option<u64>,
    #[serde(default, deserialize_with = "lenient")]
    pub base_branch: Option<String>,
}
