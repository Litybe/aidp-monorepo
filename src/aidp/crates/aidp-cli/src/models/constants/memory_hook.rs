pub use aidp_util::names::GIT_DIR;
use std::time::Duration;

/// A stage agent of the daemon carries this variable: its session is not the user's.
pub const ENV_PIPELINE_RUN: &str = "AIDP_RUN";
/// Set on the extraction process so that its own session stays silent.
pub const ENV_DISTILLING: &str = "AIDP_MEMORY_DISTILLING";
/// Value of `ENV_DISTILLING`.
pub const ENV_DISTILLING_VALUE: &str = "1";
/// Step of the hook deadline watcher.
pub const DEADLINE_POLL_MS: u64 = 50;
/// Hard upper bound of the hook deadline, whatever the settings say.
pub const HOOK_DEADLINE_CAP: std::time::Duration = std::time::Duration::from_secs(30);
/// Ledger of the prompt count already extracted per session, under the memory folder.
pub const DISTILL_LEDGER_FILE: &str = "distilled.json";
/// Extension of the file locked while the distill ledger is read and written.
pub const LEDGER_LOCK_EXTENSION: &str = "lock";
/// Outcome of each extraction, under the memory folder.
pub const DISTILL_LOG_FILE: &str = "distill.log";
/// Work folders of the extractions, under the memory folder.
pub const DISTILL_SCRATCH_DIR: &str = "distill-tmp";
/// The extraction found no agent provider to ask.
pub const NO_PROVIDER: &str = "no agent provider to extract with";
/// Field of a hook reply that names the event.
pub const EVENT_SESSION_START: &str = "SessionStart";
/// Field of a hook reply that names the event.
pub const EVENT_PROMPT_SUBMIT: &str = "UserPromptSubmit";
/// Field of a hook reply that names the event.
pub const EVENT_SUBAGENT_START: &str = "SubagentStart";
/// Read position of each transcript, under the memory folder.
pub const TRANSCRIPT_CURSOR_DIR: &str = "transcript-cursors";
/// Age past which an untouched transcript cursor is deleted: thirty days.
pub const TRANSCRIPT_CURSOR_MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Agent type a subagent without one is treated as: a generic agent reading the route's domains.
pub const GENERIC_AGENT_TYPE: &str = "general-purpose";
