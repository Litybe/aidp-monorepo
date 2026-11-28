use serde::{Deserialize, Serialize};

use super::permission_policy::PermissionPolicy;

/// Provider-neutral permission mode of a session; its wire strings are the HTTP and DB vocabulary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionMode {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "acceptEdits")]
    AcceptEdits,
    #[serde(rename = "plan")]
    Plan,
    #[serde(rename = "bypassPermissions")]
    Bypass,
    #[serde(rename = "dontAsk")]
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

    /// The mode named by `wire`, one of the strings [`Self::as_wire_str`] returns.
    pub fn parse(wire: &str) -> Option<PermissionMode> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_wire_str() == wire)
    }

    /// How the agent gets its tools in this mode; only a non-headless `default` or `acceptEdits` asks.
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

    /// The wire spelling of the mode.
    pub const fn as_wire_str(self) -> &'static str {
        match self {
            PermissionMode::Default => "default",
            PermissionMode::AcceptEdits => "acceptEdits",
            PermissionMode::Plan => "plan",
            PermissionMode::Bypass => "bypassPermissions",
            PermissionMode::DontAsk => "dontAsk",
            PermissionMode::Auto => "auto",
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/permission_mode_tests.rs"]
mod tests;
