//! Folder and file names several crates agree on.

/// Run folders of the vault.
pub const PIPELINES_DIR: &str = "Pipelines";
/// Notes of the vault.
pub const KNOWLEDGE_DIR: &str = "Knowledge";
/// Machine state inside the vault; dot-prefixed so Obsidian and every vault scanner skip it.
pub const STATE_DIR: &str = ".state";
/// Marks an Obsidian vault.
pub const OBSIDIAN_DIR: &str = ".obsidian";
/// aidp's folder, in the user's home or a project.
pub const AIDP_DIR: &str = ".aidp";
/// The daemon's state under [`AIDP_DIR`].
pub const GATEWAY_DIR_NAME: &str = "gateway";
/// Marks a git checkout.
pub const GIT_DIR: &str = ".git";
/// Pipeline templates of the skill.
pub const TEMPLATES_DIR: &str = "templates";
/// What a run says about its pull request.
pub const PR_FILE: &str = "pr.json";
/// The projects the daemon knows.
pub const PROJECTS_FILE: &str = "projects.json";
