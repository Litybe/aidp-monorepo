use crate::models::constants::settings_network::{
    DEFAULT_CONNECT_TIMEOUT_SECONDS, DEFAULT_LONG_READ_TIMEOUT_SECONDS,
    DEFAULT_READ_TIMEOUT_SECONDS, DEFAULT_WRITE_TIMEOUT_SECONDS,
};
use crate::settings::{
    seconds, BOUND_CONNECT_SECONDS, BOUND_LONG_READ_SECONDS, BOUND_TIMEOUT_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `network:` section: timeouts of the gateway's outgoing HTTP calls, read at daemon start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkSettings {
    pub connect_timeout_seconds: u64,
    pub read_timeout_seconds: u64,
    pub write_timeout_seconds: u64,
    pub long_read_timeout_seconds: u64,
}

impl NetworkSettings {
    pub fn connect_timeout(&self) -> Duration {
        seconds(BOUND_CONNECT_SECONDS, self.connect_timeout_seconds)
    }

    pub fn read_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.read_timeout_seconds)
    }

    pub fn write_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.write_timeout_seconds)
    }

    pub fn long_read_timeout(&self) -> Duration {
        seconds(BOUND_LONG_READ_SECONDS, self.long_read_timeout_seconds)
    }
}

impl Default for NetworkSettings {
    fn default() -> Self {
        NetworkSettings {
            connect_timeout_seconds: DEFAULT_CONNECT_TIMEOUT_SECONDS,
            read_timeout_seconds: DEFAULT_READ_TIMEOUT_SECONDS,
            write_timeout_seconds: DEFAULT_WRITE_TIMEOUT_SECONDS,
            long_read_timeout_seconds: DEFAULT_LONG_READ_TIMEOUT_SECONDS,
        }
    }
}
