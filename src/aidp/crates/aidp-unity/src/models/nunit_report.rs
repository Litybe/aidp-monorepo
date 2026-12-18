/// Counts and failed full names of one NUnit3 result file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NunitReport {
    pub total: u64,
    pub passed: u64,
    pub skipped: u64,
    pub failed: Vec<String>,
}
