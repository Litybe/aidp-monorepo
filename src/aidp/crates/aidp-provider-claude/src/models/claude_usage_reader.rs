use std::path::PathBuf;

/// Reads run usage from Claude Code transcripts, in `projects_dir` or where Claude Code keeps them.
pub struct ClaudeUsageReader {
    pub projects_dir: Option<PathBuf>,
}
