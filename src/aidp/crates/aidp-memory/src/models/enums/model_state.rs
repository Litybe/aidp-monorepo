use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Where the embedding model of the daemon stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ModelState {
        Stopped = "stopped",
        Loading = "loading",
        Running = "running",
        Error = "error",
    }
}
