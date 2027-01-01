//! Why stored paths are being rewritten; decides what happens around the string change.

/// The two rewrites of the stored paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewriteMode {
    /// Same folders, plain spelling: a note whose new path exists is dropped, revisions stay.
    Respell,
    /// The folder moved: a note collision fails the whole rewrite, run revisions go up.
    Move,
}
