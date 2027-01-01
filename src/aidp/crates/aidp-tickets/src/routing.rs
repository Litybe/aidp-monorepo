//! Routing a GitHub issue (or an existing local `Ticket`) to a route, per
//! `routing.yaml`'s `rules:` table (lot 8a, vision §5.3). See
//! [`crate::config::Routing`] for the file format and the load-time
//! tolerance contract; this module only defines the facts a rule matches
//! against, the rule shape, and [`route`] itself.
//!
//! Deliberately vault- and tracker-agnostic: [`RouteFacts`] is a plain data
//! struct built either from a `GithubIssue` (by the GitHub sync) or from an
//! existing `Ticket`'s frontmatter (by `aidp ticket route --from-unrouted`).
//! This module must not depend on the adapter crate.
//!
//! For a local ticket the winning rule's `service` is the service itself.
//! For a GitHub mirror it names the route: the mirror stays filed under its
//! repository's service, and the route's `repos:` entry gives the
//! template, the flow and the track.

use crate::config::Routing;
use crate::models::track::Track;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Compiled routing patterns by source text, `None` for an invalid one: a pattern never goes stale.
static COMPILED: LazyLock<Mutex<HashMap<String, Option<Regex>>>> = LazyLock::new(Mutex::default);

fn compiled(pattern: &str) -> Option<Regex> {
    aidp_util::sync::lock(&COMPILED)
        .entry(pattern.to_string())
        .or_insert_with(|| Regex::new(pattern).ok())
        .clone()
}

/// The facts a routing rule matches against. Built by the caller (the GitHub
/// sync, or `aidp ticket route --from-unrouted` reading a `Ticket`'s
/// frontmatter) — this module never constructs one itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteFacts {
    pub key: String,
    pub summary: String,
    pub issuetype: Option<String>,
    pub labels: Vec<String>,
    pub components: Vec<String>,
    pub epic: Option<String>,
    /// Issue body, searched by the `keywords` criterion with the summary.
    pub body: String,
}

/// The criteria of one rule's `match:`. Every field is optional; a criterion
/// that is `None` is not checked (vacuously true). All present criteria are
/// ANDed together by [`route`]. `summary_regex` is kept as a plain `String`
/// (not a compiled `Regex`) so `Rule`/`Routing` can keep deriving
/// `PartialEq`/`Serialize`/`Deserialize`; it is compiled on demand by
/// [`route`] and at validation time by [`compile_rules`].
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
    /// win a route (see [`route`]).
    fn is_empty(&self) -> bool {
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

/// The outcome of a successful [`route`]: the matched rule's `service`, plus
/// `template`/`track` resolved from `routing.repos[service]` (falling back to
/// `routing.defaults.track` for `track`). `template` is `None` when the
/// service has no `repos:` entry, or the entry sets no `template:` — the
/// caller then creates the ticket with `template: null`, same as
/// `Routing::template_for` today.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub service: String,
    pub template: Option<String>,
    pub track: Option<Track>,
    /// Delivery flow of the route's `repos:` entry.
    pub flow: Option<String>,
    /// Route family of the `repos:` entry (`code`, `art`, `map`, `doc`), else the rule's `service`.
    pub route: String,
}

/// Does `pattern` (exact, or a prefix ending in `*`) match `label`, ignoring case?
pub fn label_matches(pattern: &str, label: &str) -> bool {
    let pattern = pattern.trim();
    match pattern.strip_suffix('*') {
        Some(prefix) => label
            .to_ascii_lowercase()
            .starts_with(&prefix.to_ascii_lowercase()),
        None => label.eq_ignore_ascii_case(pattern),
    }
}

/// Does `keyword` appear as a whole word in `text`, ignoring case?
fn has_word(text: &str, keyword: &str) -> bool {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return false;
    }
    let pattern = format!(r"(?i)\b{}\b", regex::escape(keyword));
    compiled(&pattern).is_some_and(|re| re.is_match(text))
}

/// Does `criteria` match `facts`? Every present criterion must hold (AND); a
/// criterion absent from `criteria` never blocks a match. An entirely empty
/// `criteria` (no criterion set) never matches — callers must reject that
/// case themselves via [`RuleCriteria::is_empty`] before calling this, which
/// `route` and `compile_rules`'s tests both do.
fn criteria_match(criteria: &RuleCriteria, facts: &RouteFacts) -> bool {
    if let Some(component) = &criteria.component {
        if !facts.components.iter().any(|c| c == component) {
            return false;
        }
    }
    if let Some(label) = &criteria.label {
        if !facts.labels.iter().any(|l| label_matches(label, l)) {
            return false;
        }
    }
    if !criteria.labels.is_empty()
        && !criteria
            .labels
            .iter()
            .any(|pattern| facts.labels.iter().any(|l| label_matches(pattern, l)))
    {
        return false;
    }
    if !criteria.keywords.is_empty()
        && !criteria
            .keywords
            .iter()
            .any(|keyword| has_word(&facts.summary, keyword) || has_word(&facts.body, keyword))
    {
        return false;
    }
    if let Some(epic) = &criteria.epic {
        if facts.epic.as_deref() != Some(epic.as_str()) {
            return false;
        }
    }
    if let Some(prefix) = &criteria.key_prefix {
        let wanted = format!("{prefix}-");
        if !facts.key.starts_with(&wanted) {
            return false;
        }
    }
    if let Some(pattern) = &criteria.summary_regex {
        if !compiled(pattern).is_some_and(|re| re.is_match(&facts.summary)) {
            return false;
        }
    }
    if let Some(issuetype) = &criteria.issuetype {
        match &facts.issuetype {
            Some(actual) => {
                if !actual.eq_ignore_ascii_case(issuetype) {
                    return false;
                }
            }
            None => return false,
        }
    }
    true
}

/// Walk `routing.rules` in order and return the first rule whose `match`
/// criteria all hold against `facts` (AND between criteria; first rule wins
/// between rules). A rule with an empty `match: {}` is skipped — it would
/// otherwise swallow every issue.
///
/// On a match, `template`/`track` are resolved from `routing.repos[service]`
/// (`track` falling back to `routing.defaults.track` when the repo entry sets
/// none). When the rule's `service` has no `repos:` entry at all, a `Route`
/// is still returned (`template: None`) and one warning is printed on
/// stderr naming the rule's service — this is the documented behaviour, not
/// an error condition.
pub fn route(facts: &RouteFacts, routing: &Routing) -> Option<Route> {
    for rule in &routing.rules {
        if rule.r#match.is_empty() {
            continue;
        }
        if !criteria_match(&rule.r#match, facts) {
            continue;
        }
        let repo = routing.repos.get(&rule.service);
        if repo.is_none() {
            tracing::warn!(
                "rule matching service '{}' has no repos: entry; \
                 routing with template: null",
                rule.service
            );
        }
        let template = repo.and_then(|r| r.template.clone());
        let track = repo.and_then(|r| r.track).or(routing.defaults.track);
        let flow = repo.and_then(|r| r.flow.clone());
        let family = repo
            .and_then(|r| r.route.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| rule.service.clone());
        return Some(Route {
            service: rule.service.clone(),
            template,
            track,
            flow,
            route: family,
        });
    }
    None
}

/// Why `pattern` is not a valid `summary_regex`, `None` when it compiles.
pub fn summary_regex_error(pattern: &str) -> Option<String> {
    regex::Regex::new(pattern)
        .err()
        .map(|error| error.to_string())
}

/// Tolerantly compile the raw `rules:` YAML value into a list of [`Rule`]s.
/// Never fails: an absent or non-sequence `rules:` yields an empty list (with
/// a warning for the latter); each sequence entry is validated on its own —
/// a malformed entry, an unknown criterion key, or an uncompilable
/// `summary_regex` drops *that entry only*, with a warning naming its index
/// and the reason. This is what keeps a bad `rules:` section from ever
/// costing the file its `repos:` table (see [`crate::config::load_routing`]).
pub(crate) fn compile_rules(raw: Option<&serde_yaml::Value>) -> Vec<Rule> {
    let Some(value) = raw else {
        return Vec::new();
    };
    let Some(seq) = value.as_sequence() else {
        tracing::warn!("'rules' is not a list; ignoring it (routing.repos is kept)");
        return Vec::new();
    };

    let mut rules = Vec::with_capacity(seq.len());
    for (idx, entry) in seq.iter().enumerate() {
        match serde_yaml::from_value::<Rule>(entry.clone()) {
            Ok(rule) => {
                if let Some(pattern) = &rule.r#match.summary_regex {
                    if let Err(e) = regex::Regex::new(pattern) {
                        tracing::warn!(
                            "rules[{idx}]: invalid summary_regex \
                             '{pattern}': {e}; dropping this rule"
                        );
                        continue;
                    }
                }
                rules.push(rule);
            }
            Err(e) => {
                tracing::warn!("rules[{idx}]: malformed rule: {e}; dropping it");
            }
        }
    }
    rules
}

#[cfg(test)]
#[path = "../tests/unit/routing_tests.rs"]
mod tests;
