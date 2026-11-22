//! Defaults of the `network:` section of `config.yaml`.

pub const DEFAULT_CONNECT_TIMEOUT_SECONDS: u64 = 10;
pub const DEFAULT_READ_TIMEOUT_SECONDS: u64 = 30;
pub const DEFAULT_WRITE_TIMEOUT_SECONDS: u64 = 30;
pub const DEFAULT_LONG_READ_TIMEOUT_SECONDS: u64 = 900;
/// Smallest value a timeout or ceiling of the settings sections may take.
pub const SETTINGS_MIN_VALUE: u64 = 1;
