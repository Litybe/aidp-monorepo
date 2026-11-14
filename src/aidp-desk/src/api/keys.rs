//! Query keys: `/`-joined segments. A key invalidates every key it prefixes (`budget` covers `budget/dispatcher`).
pub const GATEWAY_STATUS: &str = "gateway/status";
pub const BUDGET: &str = "budget";
pub const DISPATCHER_BUDGET: &str = "budget/dispatcher";
pub const DISPATCHER: &str = "dispatcher";
pub const INBOX: &str = "inbox";
pub const PROJECTS: &str = "projects";
pub const TICKETS: &str = "tickets";
pub const TICKET_LIST: &str = "tickets/list";
pub const FLOWS: &str = "flows";
pub const SESSIONS: &str = "sessions";
pub const SESSIONS_LIST: &str = "sessions/list";
pub const QUEUE: &str = "queue";
pub const QUEUE_LIST: &str = "queue/list";
pub const USAGE: &str = "usage";
pub const PRS: &str = "prs";
pub const TICKET_PR: &str = "tickets/pr";
pub const AUTOMATIONS: &str = "automations";
pub const RUNS: &str = "runs";
pub const WORKTREES: &str = "worktrees";
pub const PRESETS: &str = "presets";
pub const UNITY: &str = "unity";
pub const UNITY_STATUS: &str = "unity/status";
pub const MEMORY: &str = "memory";
pub const MEMORY_MODEL: &str = "memory-model";
pub const SETTINGS: &str = "settings";

pub fn flow(key: &str) -> String {
    format!("flow/{key}")
}
pub fn ticket(key: &str) -> String {
    format!("tickets/one/{key}")
}
pub fn ticket_cost(key: &str) -> String {
    format!("tickets/cost/{key}")
}
pub fn ticket_pr(key: &str) -> String {
    format!("tickets/pr/{key}")
}
pub fn session(id: &str) -> String {
    format!("sessions/one/{id}")
}
pub fn settings(name: &str) -> String {
    format!("settings/{name}")
}

/// The queries of one ticket: detail, cost, PR and flow.
pub fn ticket_keys(key: &str) -> Vec<String> {
    vec![ticket(key), ticket_cost(key), ticket_pr(key), flow(key)]
}

/// `/tickets/<key>/…` or `/flows/<key>/…` → the ticket key.
pub fn ticket_of_path(path: &str) -> Option<&str> {
    let rest = path
        .strip_prefix("/tickets/")
        .or_else(|| path.strip_prefix("/flows/"))?;
    let (key, _) = rest.split_once('/')?;
    (!key.is_empty()).then_some(key)
}

/// After a successful action on `path`: only what it touched; the rest is left to SSE.
pub fn keys_after_action(path: &str) -> Vec<String> {
    if let Some(key) = ticket_of_path(path) {
        let mut v = ticket_keys(key);
        v.push(TICKET_LIST.into());
        v.push(QUEUE_LIST.into());
        v
    } else if path.starts_with("/prs/") {
        vec![PRS.into(), TICKET_PR.into()]
    } else if path.starts_with("/queue/") {
        vec![QUEUE_LIST.into()]
    } else if path.starts_with("/dispatcher/") {
        vec![DISPATCHER.into()]
    } else {
        vec![]
    }
}

/// Segment-aware prefix match: `memory` covers `memory/list`, not `memory-model`. Empty prefix covers all.
pub fn covers(prefix: &str, key: &str) -> bool {
    prefix.is_empty()
        || key == prefix
        || key.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
}
