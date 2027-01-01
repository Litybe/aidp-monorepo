/// One changed path of a `git diff --raw` listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    pub new_mode: String,
    /// The blob `HEAD` holds at this path.
    pub new_sha: String,
    pub status: String,
    pub path: String,
}
