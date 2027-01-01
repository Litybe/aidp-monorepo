use crate::models::constants::hermes_acp::{DEFAULT_TRANSPORT, TRANSPORT_ACP};
use aidp_provider_stdio::models::constants::child_process::STREAM_JSON;
use aidp_util::env::HERMES_TRANSPORT_ENV;

/// How a Hermes session talks to the CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HermesTransport {
    StreamJson,
    Acp,
}

impl HermesTransport {
    /// The transport named by `value`, case-insensitive; the default for anything else.
    pub fn parse(value: Option<&str>) -> Self {
        match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some(TRANSPORT_ACP) => Self::Acp,
            Some(STREAM_JSON) => Self::StreamJson,
            _ => DEFAULT_TRANSPORT,
        }
    }

    /// The transport the environment asks for.
    pub fn from_env() -> Self {
        Self::parse(std::env::var(HERMES_TRANSPORT_ENV).ok().as_deref())
    }
}
