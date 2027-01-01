//! Environment variables several crates agree on: names, switch values, `${NAME}` references, `.env` text.

use std::collections::BTreeMap;

/// Root of the skill the binary reads its templates from.
pub const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
/// State directory of the daemon.
pub const GATEWAY_DIR_ENV: &str = "AIDP_GATEWAY_DIR";
/// The run a command works on when none is named.
pub const RUN_ENV: &str = "AIDP_RUN";
/// Set when nobody is there to approve a gate.
pub const AUTO_APPROVE_GATES_ENV: &str = "AIDP_AUTO_APPROVE_GATES";
/// The `aidp` executable a child must call.
pub const AIDP_BIN_ENV: &str = "AIDP_BIN";
/// Token of the HTTP API.
pub const ENV_UI_TOKEN: &str = "AIDP_UI_TOKEN";
/// Browser origins the HTTP API accepts.
pub const ENV_ALLOWED_ORIGINS: &str = "AIDP_ALLOWED_ORIGINS";
/// The `hermes` executable, when not the one on `PATH`.
pub const HERMES_BIN_ENV: &str = "AIDP_HERMES_BIN";
/// Hermes' own state directory.
pub const HERMES_HOME_ENV: &str = "HERMES_HOME";
/// Root of the vault; `off` disables it.
pub const VAULT_ENV: &str = "AIDP_VAULT";
/// Folder the ticket worktrees are created in.
pub const WORKTREE_ROOT_ENV: &str = "AIDP_WORKTREE_ROOT";
/// The pipeline stage a child process runs.
pub const STAGE_ENV: &str = "AIDP_STAGE";
/// Set for a session nobody watches.
pub const AUTONOMOUS_ENV: &str = "AIDP_AUTONOMOUS";
/// Set for a session started without a terminal.
pub const HEADLESS_SESSION_ENV: &str = "AIDP_HEADLESS_SESSION";
/// Branch a session may push.
pub const ALLOWED_PUSH_BRANCH_ENV: &str = "AIDP_ALLOWED_PUSH_BRANCH";
/// Longest chain of sessions launching sessions.
pub const MAX_CHAIN_DEPTH_ENV: &str = "AIDP_MAX_CHAIN_DEPTH";
/// Budget utilization above which nothing more launches.
pub const MAX_UTILIZATION_ENV: &str = "AIDP_MAX_UTILIZATION";
/// Set to forbid every outbound call.
pub const OFFLINE_ENV: &str = "AIDP_OFFLINE";
/// Set to serve the HTTP API read-only.
pub const READ_ONLY_ENV: &str = "AIDP_READ_ONLY";
/// Token the CLI hooks present to the daemon.
pub const HOOK_TOKEN_ENV: &str = "AIDP_HOOK_TOKEN";
/// Folder the daemon serves the studio from.
pub const UI_DIR_ENV: &str = "AIDP_UI_DIR";
/// Confirms a state directory outside the default one.
pub const GATEWAY_DIR_ACK_ENV: &str = "AIDP_GATEWAY_DIR_ACK";
/// The automation a command runs for.
pub const AUTOMATION_ID_ENV: &str = "AIDP_AUTOMATION_ID";
/// The automation run a command runs for.
pub const AUTOMATION_RUN_ID_ENV: &str = "AIDP_AUTOMATION_RUN_ID";
/// What fired the automation.
pub const AUTOMATION_CONTEXT_ENV: &str = "AIDP_AUTOMATION_CONTEXT";
/// Set while a memory distillation runs, so it does not start another.
pub const MEMORY_DISTILLING_ENV: &str = "AIDP_MEMORY_DISTILLING";
/// Price table of the models.
pub const MODEL_PRICES_ENV: &str = "AIDP_MODEL_PRICES";
/// The `graphify` executable.
pub const GRAPHIFY_BIN_ENV: &str = "AIDP_GRAPHIFY_BIN";
/// The `claude` executable.
pub const CLAUDE_BIN_ENV: &str = "AIDP_CLAUDE_BIN";
/// Folder of the Claude Code transcripts.
pub const CLAUDE_PROJECTS_DIR_ENV: &str = "AIDP_CLAUDE_PROJECTS_DIR";
/// Keeps an API key in the environment of a Claude session.
pub const ALLOW_API_KEY_ENV: &str = "AIDP_ALLOW_API_KEY";
/// The `gemini` executable.
pub const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
/// The `antigravity` executable.
pub const ANTIGRAVITY_BIN_ENV: &str = "AIDP_ANTIGRAVITY_BIN";
/// Makes the default state directory unusable.
pub const FORBID_DEFAULT_STATE_ENV: &str = "AIDP_FORBID_DEFAULT_STATE";
/// Lifts the default state directory guard, even inside a test binary.
pub const ALLOW_DEFAULT_STATE_ENV: &str = "AIDP_ALLOW_DEFAULT_STATE";
/// The aidp sources, for a binary installed away from its workspace.
pub const SOURCES_ENV: &str = "AIDP_SRC";
/// Local clone of the daemon repository.
pub const ENV_SOURCE_ROOT: &str = "AIDP_SOURCE_ROOT";
/// Log filter of the CLI.
pub const LOG_ENV: &str = "AIDP_LOG";
/// Set in the prompt of every stage an agent runs.
pub const AGENT_SESSION_ENV: &str = "AIDP_AGENT_SESSION";
/// The Unity `Editor.log`, when not at its default place.
pub const UNITY_LOG_ENV: &str = "AIDP_UNITY_EDITOR_LOG";
/// File a Unity test run writes its progress to.
pub const TEST_PROGRESS_ENV: &str = "AIDP_TEST_PROGRESS";
/// Transport of the Hermes sessions.
pub const HERMES_TRANSPORT_ENV: &str = "AIDP_HERMES_TRANSPORT";
/// Largest request body the HTTP API reads.
pub const MAX_BODY_BYTES_ENV: &str = "AIDP_MAX_BODY_BYTES";
/// Most requests the HTTP API serves at once.
pub const MAX_INFLIGHT_REQUESTS_ENV: &str = "AIDP_MAX_INFLIGHT_REQUESTS";
/// The user's home on Unix.
pub const HOME_ENV: &str = "HOME";
/// The user's home on Windows.
pub const USER_PROFILE_ENV: &str = "USERPROFILE";
/// Per-user application data on Windows.
pub const LOCAL_APP_DATA_ENV: &str = "LOCALAPPDATA";

/// The token of `AIDP_UI_TOKEN`, trimmed; `None` when unset or blank.
pub fn ui_token() -> Option<String> {
    std::env::var(ENV_UI_TOKEN)
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

const ENABLED_VALUES: [&str; 4] = ["1", "true", "yes", "on"];
const REFERENCE_OPEN: &str = "${";
const REFERENCE_CLOSE: char = '}';
const DEFAULT_SEPARATOR: &str = ":-";

/// Whether the text of a switch or flag turns it on: `1`, `true`, `yes` or `on`, in any case.
pub fn is_enabled(value: &str) -> bool {
    let value = value.trim();
    ENABLED_VALUES
        .iter()
        .any(|enabled| value.eq_ignore_ascii_case(enabled))
}

/// The text before the first closed reference, its name, its default and the text after it.
fn next_reference(text: &str) -> Option<(&str, &str, Option<&str>, &str)> {
    let (before, opened) = text.split_once(REFERENCE_OPEN)?;
    let (reference, after) = opened.split_once(REFERENCE_CLOSE)?;
    let (name, fallback) = match reference.split_once(DEFAULT_SEPARATOR) {
        Some((name, fallback)) => (name, Some(fallback)),
        None => (reference, None),
    };
    Some((before, name, fallback, after))
}

/// The name and default of each `${NAME}` or `${NAME:-default}` of `text`.
pub fn references(text: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let (_, name, fallback, after) = next_reference(rest)?;
        rest = after;
        Some((name, fallback))
    })
}

/// Whether `text` opens a `${` it never closes.
pub fn has_unclosed_reference(text: &str) -> bool {
    text.rsplit_once(REFERENCE_OPEN)
        .is_some_and(|(_, last)| !last.contains(REFERENCE_CLOSE))
}

/// `text` with each reference replaced by `lookup`, else by its default; an unclosed `${` stays.
/// The error lists the names that have neither.
pub fn expand(text: &str, lookup: &dyn Fn(&str) -> Option<String>) -> Result<String, Vec<String>> {
    let mut expanded = String::new();
    let mut missing = Vec::new();
    let mut rest = text;
    while let Some((before, name, fallback, after)) = next_reference(rest) {
        expanded.push_str(before);
        match lookup(name).or_else(|| fallback.map(str::to_string)) {
            Some(value) => expanded.push_str(&value),
            None => missing.push(name.to_string()),
        }
        rest = after;
    }
    expanded.push_str(rest);
    if missing.is_empty() {
        Ok(expanded)
    } else {
        Err(missing)
    }
}

/// The `NAME=value` lines of a `.env` text, quotes around a value dropped, `#` lines skipped.
pub fn parse_dotenv(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| {
            let value = value.trim().trim_matches(['"', '\'']);
            (name.trim().to_string(), value.to_string())
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/env_tests.rs"]
mod tests;
