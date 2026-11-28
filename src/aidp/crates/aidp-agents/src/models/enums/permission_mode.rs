use serde::{Deserialize, Serialize};

use super::permission_policy::PermissionPolicy;
use crate::models::constants::permission_mode as wire;

/// Provider-neutral permission mode; the neutral wire strings are emitted, the legacy ones still parse.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionMode {
    #[default]
    #[serde(rename = "ask", alias = "default")]
    Default,
    #[serde(rename = "accept_edits", alias = "acceptEdits")]
    AcceptEdits,
    #[serde(rename = "plan")]
    Plan,
    #[serde(rename = "bypass", alias = "bypassPermissions")]
    Bypass,
    #[serde(rename = "deny_unlisted", alias = "dontAsk")]
    DontAsk,
    #[serde(rename = "auto")]
    Auto,
}

impl PermissionMode {
    /// Every variant, for callers that must cover the whole set.
    pub const ALL: [PermissionMode; 6] = [
        PermissionMode::Default,
        PermissionMode::AcceptEdits,
        PermissionMode::Plan,
        PermissionMode::Bypass,
        PermissionMode::DontAsk,
        PermissionMode::Auto,
    ];

    /// What a native stage session asks its agent for first.
    pub const STAGE_PREFERRED: PermissionMode = PermissionMode::Bypass;

    /// What a native stage session asks for once the agent refused [`PermissionMode::STAGE_PREFERRED`].
    pub const STAGE_FALLBACK: PermissionMode = PermissionMode::Auto;

    /// What a headless launch runs in when it asked for no mode or for `default`.
    pub const HEADLESS_DEFAULT: PermissionMode = PermissionMode::DontAsk;

    /// A headless launch's mode: `requested`, or [`Self::HEADLESS_DEFAULT`] when absent or `default`.
    pub const fn headless(requested: Option<PermissionMode>) -> PermissionMode {
        match requested {
            None | Some(PermissionMode::Default) => Self::HEADLESS_DEFAULT,
            Some(mode) => mode,
        }
    }

    /// The mode named by `name`: a string [`Self::as_wire_str`] returns, or its legacy alias.
    pub fn parse(name: &str) -> Option<PermissionMode> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_wire_str() == name || mode.legacy_wire_str() == name)
    }

    /// True when `name`, neutral or legacy spelling, names this mode.
    pub fn is_named(self, name: &str) -> bool {
        Self::parse(name) == Some(self)
    }

    /// How the agent gets its tools in this mode; only a non-headless `ask` or `accept_edits` asks.
    pub const fn policy(self, headless: bool) -> PermissionPolicy {
        match self {
            PermissionMode::Plan => PermissionPolicy::Plan,
            PermissionMode::DontAsk if headless => PermissionPolicy::Headless,
            PermissionMode::Bypass | PermissionMode::Auto | PermissionMode::DontAsk => {
                PermissionPolicy::Bypass
            }
            _ if headless => PermissionPolicy::Headless,
            _ => PermissionPolicy::Default,
        }
    }

    /// The neutral wire spelling of the mode, the one emitted everywhere.
    pub const fn as_wire_str(self) -> &'static str {
        match self {
            PermissionMode::Default => wire::ASK,
            PermissionMode::AcceptEdits => wire::ACCEPT_EDITS,
            PermissionMode::Plan => wire::PLAN,
            PermissionMode::Bypass => wire::BYPASS,
            PermissionMode::DontAsk => wire::DENY_UNLISTED,
            PermissionMode::Auto => wire::AUTO,
        }
    }

    /// The spelling used before the neutral names, still accepted as an alias.
    pub const fn legacy_wire_str(self) -> &'static str {
        match self {
            PermissionMode::Default => wire::LEGACY_DEFAULT,
            PermissionMode::AcceptEdits => wire::LEGACY_ACCEPT_EDITS,
            PermissionMode::Plan => wire::PLAN,
            PermissionMode::Bypass => wire::LEGACY_BYPASS,
            PermissionMode::DontAsk => wire::LEGACY_DONT_ASK,
            PermissionMode::Auto => wire::AUTO,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/permission_mode_tests.rs"]
mod tests;
