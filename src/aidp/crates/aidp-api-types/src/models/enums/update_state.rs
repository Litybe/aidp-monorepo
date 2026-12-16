use serde::{Deserialize, Serialize};

/// Where the update of the suite stands: from nothing to do up to a package applied by the launcher.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    #[default]
    Idle,
    Downloading,
    Downloaded,
    Pending,
    Applying,
    Error,
}
