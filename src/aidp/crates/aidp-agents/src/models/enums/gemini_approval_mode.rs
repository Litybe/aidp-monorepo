use crate::models::constants::permission_mode;

/// Value of `gemini --approval-mode`: what the Gemini CLI does with a tool that needs approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeminiApprovalMode {
    Default,
    AutoEdit,
    Yolo,
    Plan,
}

impl GeminiApprovalMode {
    /// The mode of an aidp permission mode; anything unknown stays on the strictest, `default`.
    pub fn for_permission_mode(permission_mode: &str) -> Self {
        match permission_mode {
            permission_mode::ACCEPT_EDITS => Self::AutoEdit,
            permission_mode::BYPASS_PERMISSIONS | permission_mode::AUTO => Self::Yolo,
            permission_mode::PLAN => Self::Plan,
            _ => Self::Default,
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
