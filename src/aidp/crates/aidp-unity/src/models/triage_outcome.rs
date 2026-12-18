/// Failed tests sorted into real failures, flaky ones and known failures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TriageOutcome {
    pub ko: Vec<String>,
    pub flaky: Vec<String>,
    pub known_failures: Vec<String>,
}
