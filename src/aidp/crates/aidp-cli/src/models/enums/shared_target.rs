/// A provider that receives the shared `~/.agents` skills and MCP servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedTarget {
    Claude,
    Antigravity,
}

impl SharedTarget {
    /// Every target, in sync order.
    pub const ALL: [SharedTarget; 2] = [SharedTarget::Claude, SharedTarget::Antigravity];

    /// Short label used in plan lines.
    pub fn label(self) -> &'static str {
        match self {
            SharedTarget::Claude => "claude",
            SharedTarget::Antigravity => "antigravity",
        }
    }
}
