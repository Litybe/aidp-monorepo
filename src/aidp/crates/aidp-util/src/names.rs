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
/// Pipeline templates of a project.
pub const PROJECT_FLOW_DIR: &str = ".aidp/pipeline/flow";
/// Run folders of a workspace from before the vault.
pub const LEGACY_PIPELINES_DIR: &str = ".aidp/pipelines";
/// Marks a git checkout.
pub const GIT_DIR: &str = ".git";
/// Pipeline templates of the skill.
pub const TEMPLATES_DIR: &str = "templates";
/// Folder of the Hermes home under the local application data directory.
pub const HERMES_APP_DIR: &str = "hermes";
/// What a run says about its pull request.
pub const PR_FILE: &str = "pr.json";
/// The projects the daemon knows.
pub const PROJECTS_FILE: &str = "projects.json";
/// Settings of the user under [`AIDP_DIR`].
pub const CONFIG_JSON_FILE: &str = "config.json";
/// Settings of the daemon and its dispatcher.
pub const CONFIG_YAML_FILE: &str = "config.yaml";
/// Which service takes which ticket.
pub const ROUTING_FILE: &str = "routing.yaml";
/// Skills of a CLI home or a project.
pub const SKILLS_DIR: &str = "skills";
/// What makes a folder a skill.
pub const SKILL_MANIFEST: &str = "SKILL.md";
/// The CLI-neutral agents folder.
pub const AGENTS_DIR: &str = ".agents";
/// Gemini's folder.
pub const GEMINI_DIR: &str = ".gemini";
/// Ticket worktrees under a project.
pub const WORKTREES_DIR: &str = "worktrees";
/// Added to the name of a file to keep its previous content.
pub const BACKUP_SUFFIX: &str = ".bak";
