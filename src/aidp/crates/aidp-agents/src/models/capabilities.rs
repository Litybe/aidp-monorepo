use serde::{Deserialize, Serialize};

/// What a provider supports; the gateway reads `resume` and refuses a resume without it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    pub resume: bool,
    #[serde(default)]
    pub fork: bool,
    /// Takes images in a message; the gateway refuses a launch carrying some without it.
    #[serde(default)]
    pub images: bool,
}
