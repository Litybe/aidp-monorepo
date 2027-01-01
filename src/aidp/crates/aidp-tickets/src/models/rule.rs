use crate::models::rule_criteria::RuleCriteria;
use serde::{Deserialize, Serialize};

/// One entry of `routing.yaml`'s `rules:` list. The YAML key is `match`, a
/// Rust keyword, hence the raw identifier `r#match`. `route:` is accepted as
/// a synonym of `service:`, the clearer word for a GitHub mirror.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default)]
    pub r#match: RuleCriteria,
    #[serde(alias = "route")]
    pub service: String,
}
