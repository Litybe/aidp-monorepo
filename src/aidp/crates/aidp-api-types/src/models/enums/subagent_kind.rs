use serde::{Deserialize, Serialize};

/// Claude `Task`/`Agent` (`task`) or Hermes `delegate_task` (`delegate`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum SubagentKind {
    #[default]
    Task,
    Delegate,
}
