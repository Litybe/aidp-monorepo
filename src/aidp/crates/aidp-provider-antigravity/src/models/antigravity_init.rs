use serde::Deserialize;

/// The `init` object of an `init` event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct AntigravityInit {
    #[serde(default)]
    pub model: Option<String>,
}
