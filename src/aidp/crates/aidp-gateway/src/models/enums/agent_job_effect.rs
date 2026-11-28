/// What the board must do after an agent job transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentJobEffect {
    /// The job ended without a host result: record this failure reason as its verdict.
    Fail(&'static str),
}
