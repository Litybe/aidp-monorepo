//! The models Claude Code offers on its own login, and the efforts its `--effort` flag takes.

pub const CLAUDE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Models that take an effort.
pub const EFFORT_MODELS: [&str; 3] = ["sonnet", "opus", "fable"];
/// Models that take none.
pub const PLAIN_MODELS: [&str; 1] = ["haiku"];
