//! What one rewrite of the stored paths changed.

/// Changed rows per kind; a run counts once even when its cold data changed too.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RewrittenPaths {
    pub markers: usize,
    pub runs: usize,
    pub notes: usize,
}
