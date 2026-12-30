use super::CiPlatformProgress;

/// A folded progress file and the instant of its last event.
#[derive(Debug, Clone, PartialEq)]
pub struct CiPlatformFold {
    pub progress: CiPlatformProgress,
    pub last_at: Option<i64>,
}
