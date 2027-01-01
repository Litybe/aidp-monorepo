//! One entry of `git status --porcelain -z`.

/// The raw `XY` status characters and the path; `orig_path` is the source of a rename or copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PorcelainEntry {
    pub code: String,
    pub path: String,
    pub orig_path: Option<String>,
}
