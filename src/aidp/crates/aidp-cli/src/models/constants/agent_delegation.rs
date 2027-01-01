//! Defaults and markers of `aidp agents run`.

use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_core::models::enums::{AgentRole, ModelTier};

/// Model tier a delegated agent runs on when none is named.
pub const DEFAULT_TIER: &str = ModelTier::Medium.as_str();
/// Agent role of a delegated task or a routing preview when none is named.
pub const DEFAULT_ROLE: &str = AgentRole::Executor.as_str();
/// Permission mode of a delegated agent when none is named.
pub const DEFAULT_PERMISSION_MODE: &str = PermissionMode::AcceptEdits.legacy_wire_str();
/// Longest delegated task, in seconds, when no timeout is named.
pub const DEFAULT_TIMEOUT_SECS: u64 = 1800;
/// Longest wait for one agent event before the deadline is looked at again.
pub const EVENT_POLL_MS: u64 = 250;
/// Extension of a registered agent file.
pub const AGENT_EXTENSION: &str = "md";
/// Characters of a failed agent's output kept in the error message.
pub const FAILURE_TAIL_CHARS: usize = 600;
/// Exit code of a delegated task stopped by Ctrl-C or SIGTERM: 128 plus SIGINT.
pub const INTERRUPTED_EXIT_CODE: i32 = 130;
/// Reason recorded for a provider the routing skipped because it refuses the delegated launch.
pub const REFUSES_LAUNCH: &str = "refuses this launch";
