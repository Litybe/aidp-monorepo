/// A word of the command line, the HTTP API or a note that names no ticket value.
#[derive(Debug, thiserror::Error)]
pub enum WordError {
    #[error(
        "unknown status `{0}`: expected todo/queued/in-progress/in-review/done/blocked/cancelled"
    )]
    Status(String),
    #[error("unknown source `{0}`: expected github/local")]
    Source(String),
    #[error("unknown issue type `{0}`: expected story/task/bug/spike")]
    IssueType(String),
    #[error("unknown track `{word}`: expected {expected}")]
    Track {
        word: String,
        expected: &'static str,
    },
    #[error("unknown priority `{0}`: expected highest/high/medium/low/lowest, P1..P5, or 1..5")]
    Priority(String),
}
