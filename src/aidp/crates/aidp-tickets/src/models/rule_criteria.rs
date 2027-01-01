use serde::{Deserialize, Serialize};

/// The criteria of one rule's `match:`. Every field is optional; a criterion
/// that is `None` is not checked (vacuously true). All present criteria are
/// ANDed together by [`crate::routing::route`]. `summary_regex` is kept as a plain `String`
/// (not a compiled `Regex`) so `Rule`/`Routing` can keep deriving
/// `PartialEq`/`Serialize`/`Deserialize`; it is compiled on demand by
/// [`crate::routing::route`] and at validation time by `compile_rules`.
///
/// `label` and every entry of `labels` compare case-insensitively and accept
/// a trailing `*` as a prefix glob (`pixel:*`); `labels` holds when any entry
/// matches. `keywords` holds when any keyword appears as a whole word,
/// case-insensitively, in the summary or the body.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RuleCriteria {
    pub component: Option<String>,
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    pub epic: Option<String>,
    pub key_prefix: Option<String>,
    pub summary_regex: Option<String>,
    pub issuetype: Option<String>,
}

impl RuleCriteria {
    /// True when no criterion is set at all — such a `match: {}` must never
    /// win a route (see [`crate::routing::route`]).
    pub(crate) fn is_empty(&self) -> bool {
        self.component.is_none()
            && self.label.is_none()
            && self.labels.is_empty()
            && self.keywords.is_empty()
            && self.epic.is_none()
            && self.key_prefix.is_none()
            && self.summary_regex.is_none()
            && self.issuetype.is_none()
    }
}
