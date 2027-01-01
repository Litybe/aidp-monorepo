use clap::ValueEnum;

/// The Claude Code event a memory hook answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MemoryHookEvent {
    SessionStart,
    Prompt,
    Stop,
    PreCompact,
    SessionEnd,
    SubagentStart,
}

impl MemoryHookEvent {
    /// The name Claude Code gives the event in its settings and reads back in a reply.
    pub fn hook_name(self) -> &'static str {
        match self {
            Self::SessionStart => "SessionStart",
            Self::Prompt => "UserPromptSubmit",
            Self::Stop => "Stop",
            Self::PreCompact => "PreCompact",
            Self::SessionEnd => "SessionEnd",
            Self::SubagentStart => "SubagentStart",
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/memory_hook_event_tests.rs"]
mod tests;
