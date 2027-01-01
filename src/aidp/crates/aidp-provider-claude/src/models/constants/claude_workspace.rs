//! Files and directory Claude Code keeps inside a repository or worktree.

pub const WORKSPACE_DIR: &str = ".claude";
pub const LOCAL_SETTINGS_FILE: &str = ".claude/settings.local.json";
pub const AUTH_ARGS: [&str; 2] = ["auth", "status"];

pub const HOME_AGENTS_DIR: &str = ".claude/agents";
pub const HOME_COMMANDS_DIR: &str = ".claude/commands";
pub const HOME_SKILLS_DIR: &str = ".claude/skills";
pub const HOME_SETTINGS_FILE: &str = ".claude/settings.json";
pub const PROJECTS_DIR: &str = "projects";
pub const TRANSCRIPT_EXT: &str = "jsonl";
pub const HOME_TRANSCRIPTS_DIR: &str = ".claude/projects";
pub const TRANSCRIPTS_ENV: &str = "AIDP_CLAUDE_PROJECTS_DIR";
