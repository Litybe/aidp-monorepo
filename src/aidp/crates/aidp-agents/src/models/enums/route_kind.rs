use serde::{Deserialize, Serialize};

/// What launches the agent: a pipeline stage, a free session or a delegated task.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "ProviderKind"))]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    Stage,
    #[default]
    Session,
    Delegation,
}

impl RouteKind {
    /// The word the config and the decision record use.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Session => "session",
            Self::Delegation => "delegation",
        }
    }
}
