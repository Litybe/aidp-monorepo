//! Where Claude Code keeps its transcripts and how it names a project's folder.

use aidp_util::env::CLAUDE_PROJECTS_DIR_ENV;
use std::path::{Path, PathBuf};

use crate::models::constants::claude_workspace::{HOME_TRANSCRIPTS_DIR, PROJECTS_DIR};

/// `AIDP_CLAUDE_PROJECTS_DIR` when set and not empty, else `~/.claude/projects`.
pub fn projects_dir() -> Option<PathBuf> {
    std::env::var_os(CLAUDE_PROJECTS_DIR_ENV)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| aidp_util::paths::home_dir().map(|home| home.join(HOME_TRANSCRIPTS_DIR)))
}

/// The transcripts directory of the config directory `config_dir`.
pub fn config_projects_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(PROJECTS_DIR)
}

/// Claude Code's folder name for a project path: every other character than `[A-Za-z0-9]` is `-`.
pub fn project_slug(cwd: &str) -> String {
    cwd.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}
