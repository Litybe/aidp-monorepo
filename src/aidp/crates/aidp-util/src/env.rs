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
