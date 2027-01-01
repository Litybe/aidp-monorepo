use aidp_agents::models::enums::permission_mode::PermissionMode;

/// Value of `gemini --approval-mode`: what the Gemini CLI does with a tool that needs approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeminiApprovalMode {
    Default,
    AutoEdit,
    Yolo,
    Plan,
}

impl GeminiApprovalMode {
    /// The approval mode of a neutral permission mode. `ask` and `deny_unlisted` both stay on
    /// `default`: the CLI has no host to ask. `auto` maps to `yolo` only once the launch accepted that.
    pub const fn for_permission_mode(mode: PermissionMode) -> Self {
        match mode {
            PermissionMode::AcceptEdits => Self::AutoEdit,
            PermissionMode::Bypass | PermissionMode::Auto => Self::Yolo,
            PermissionMode::Plan => Self::Plan,
            PermissionMode::Default | PermissionMode::DontAsk => Self::Default,
        }
    }

    /// The value the flag takes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::AutoEdit => "auto_edit",
            Self::Yolo => "yolo",
            Self::Plan => "plan",
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gemini_approval_mode_tests.rs"]
mod tests;
