use std::collections::{BTreeMap, HashSet};

/// What the session manager remembers for routing: cooldown ends, auto-routed live sessions,
/// and ended auto-routed sessions that failed on a quota error and are not yet collected.
#[derive(Debug, Default)]
pub struct RoutingState {
    pub cooldowns: BTreeMap<String, i64>,
    pub routed: HashSet<String>,
    pub quota_failed: HashSet<String>,
}
