//! The one compilation of user-written glob patterns.

/// A pattern `glob` refuses, shown quoted with the reason.
#[derive(Debug, thiserror::Error)]
#[error("\"{pattern}\": {reason}")]
pub(crate) struct InvalidGlob {
    pattern: String,
    reason: glob::PatternError,
}

/// Compiles each pattern, in order; the caller decides what a refused one costs.
pub(crate) fn compile_globs(patterns: &[String]) -> Vec<Result<glob::Pattern, InvalidGlob>> {
    patterns
        .iter()
        .map(|pattern| {
            glob::Pattern::new(pattern).map_err(|reason| InvalidGlob {
                pattern: pattern.clone(),
                reason,
            })
        })
        .collect()
}
