//! Names and separators used to resolve and report a stage's skills.

pub use aidp_util::env::SKILL_ROOT_ENV;

/// Separator between a plan stage name and its task id in a result key.
pub const PLAN_TASK_SEPARATOR: char = '#';
/// Skill that only has a purpose when the run carries a knowledge graph.
pub const GRAPHIFY_CONTEXT_SKILL: &str = "graphify-context";
/// Prefix of the compile warning naming a stage that lost an unavailable skill.
pub const SKILL_DROPPED_WARNING_PREFIX: &str = "skill dropped, no knowledge graph for this run";
/// Separator between the warning prefix and the skill name.
pub const SKILL_DROPPED_WARNING_SEPARATOR: &str = ": ";
/// Text between the skill name and the stage name in the drop warning.
pub const SKILL_DROPPED_WARNING_STAGE_TEXT: &str = " removed from stage ";
pub const CLAUDE_DIRECTORY: &str = ".claude";
pub const INSTALLED_SKILL_DIRECTORY_PREFIX: &str = "ai-dev-pipeline-";
pub const INSTALLED_SKILL_GENERATIONS: [&str; 4] = ["v7", "v6", "v5", "v4"];

/// Start of a mandatory skill call line of the "## Skills" section, written and read back.
pub const SKILL_CALL_PREFIX: &str = "- Skill(\"";
