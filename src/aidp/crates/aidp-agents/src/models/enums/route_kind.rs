use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// What launches the agent: a pipeline stage, a free session or a delegated task.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[cfg_attr(feature = "ts", ts(rename = "ProviderKind"))]
    pub enum RouteKind {
        Stage = "stage",
        #[default]
        Session = "session",
        Delegation = "delegation",
    }
}
