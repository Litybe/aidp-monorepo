//! `AIDP_OFFLINE=1`: no `gh` process is spawned, `git push|fetch|pull` is refused and no GitHub pull, label write-back, comment or PR
//! action runs, so a daemon started on a copy of a vault cannot touch the real repository.

use crate::models::constants::offline::{
    ANNOUNCEMENT, ENABLED_VALUES, GH_PROGRAM_STEM, GIT_OPTIONS_WITH_VALUE, GIT_PROGRAM_STEM,
    NETWORK_GIT_VERBS, OFFLINE_ENV, REFUSAL,
};
use std::ffi::OsStr;
use std::sync::Once;

/// True when `value` (the content of `AIDP_OFFLINE`) turns the switch on.
pub fn is_enabled_value(value: Option<&OsStr>) -> bool {
    value
        .and_then(OsStr::to_str)
        .is_some_and(|text| ENABLED_VALUES.contains(&text.trim().to_ascii_lowercase().as_str()))
}

/// True when the switch is on in this process.
pub fn is_offline() -> bool {
    is_enabled_value(std::env::var_os(OFFLINE_ENV).as_deref())
}

/// An error naming the switch when it is on; call it before any GitHub call.
pub fn ensure_online() -> anyhow::Result<()> {
    if is_offline() {
        anyhow::bail!(REFUSAL);
    }
    Ok(())
}

/// True when `program` is the `gh` CLI, by file stem (`gh`, `GH.EXE`, `C:\tools\gh.exe`).
pub fn is_gh_program(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let stem = name.split('.').next().unwrap_or(name);
    stem.eq_ignore_ascii_case(GH_PROGRAM_STEM)
}

/// True when `program` is `git` and its subcommand, found after the global options, talks to a remote.
pub fn is_network_git(program: &str, args: &[String]) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let stem = name.split('.').next().unwrap_or(name);
    stem.eq_ignore_ascii_case(GIT_PROGRAM_STEM)
        && git_verb(args).is_some_and(|verb| NETWORK_GIT_VERBS.contains(&verb))
}

fn git_verb(args: &[String]) -> Option<&str> {
    let mut remaining = args.iter().map(String::as_str);
    while let Some(arg) = remaining.next() {
        if GIT_OPTIONS_WITH_VALUE.contains(&arg) {
            remaining.next();
        } else if !arg.starts_with('-') {
            return Some(arg);
        }
    }
    None
}

/// The refusal of a `gh` spawn while the switch is on.
pub fn refusal() -> std::io::Error {
    std::io::Error::other(REFUSAL)
}

/// Logs the one startup line when the switch is on; later calls do nothing.
pub fn announce() {
    static ANNOUNCED: Once = Once::new();
    if is_offline() {
        ANNOUNCED.call_once(|| tracing::warn!("{ANNOUNCEMENT}"));
    }
}

#[cfg(test)]
#[path = "../tests/unit/offline_tests.rs"]
mod tests;
