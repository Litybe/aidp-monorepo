//! The tool rules of one launch.

/// The rules allowed and refused to a session, filled by each source and emitted once.
#[derive(Debug, Default)]
pub struct ToolRules {
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}
