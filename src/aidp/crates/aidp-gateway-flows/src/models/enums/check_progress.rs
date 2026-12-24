/// Where one check of a PR head stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckProgress {
    Pending,
    Passed,
    Failed,
}
