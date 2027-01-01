use serde::{Deserialize, Serialize};

use super::permission_policy::PermissionPolicy;
use crate::models::constants::permission_mode as wire;

aidp_util::string_enum! {
    /// Provider-neutral permission mode; the neutral wire strings are emitted, the legacy ones still parse.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum PermissionMode via as_wire_str {
        #[default]
        #[serde(alias = "default")]
        Default = "ask",
        #[serde(alias = "acceptEdits")]
        AcceptEdits = "accept_edits",
        Plan = "plan",
        #[serde(alias = "bypassPermissions")]
        Bypass = "bypass",
        #[serde(alias = "dontAsk")]
        DontAsk = "deny_unlisted",
        Auto = "auto",
    }
}

impl PermissionMode {
    /// Every mode, in the order a front lists them and a refusal names them.
    pub const OFFERED: [PermissionMode; Self::ALL.len()] = [
        PermissionMode::Default,
        PermissionMode::AcceptEdits,
        PermissionMode::Bypass,
        PermissionMode::Plan,
        PermissionMode::Auto,
        PermissionMode::DontAsk,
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

    /// The spelling used before the neutral names, still accepted as an alias.
    pub const fn legacy_wire_str(self) -> &'static str {
        match self {
            PermissionMode::Default => wire::LEGACY_DEFAULT,
            PermissionMode::AcceptEdits => wire::LEGACY_ACCEPT_EDITS,
            PermissionMode::Plan => self.as_wire_str(),
            PermissionMode::Bypass => wire::LEGACY_BYPASS,
            PermissionMode::DontAsk => wire::LEGACY_DONT_ASK,
            PermissionMode::Auto => self.as_wire_str(),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/permission_mode_tests.rs"]
mod tests;
