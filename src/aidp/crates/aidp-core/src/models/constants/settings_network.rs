//! Defaults of the `network:` section of `config.yaml`.

pub const DEFAULT_CONNECT_TIMEOUT_SECONDS: u64 = 10;
pub const DEFAULT_READ_TIMEOUT_SECONDS: u64 = 30;
pub const DEFAULT_WRITE_TIMEOUT_SECONDS: u64 = 30;
pub const DEFAULT_LONG_READ_TIMEOUT_SECONDS: u64 = 900;
/// Smallest value a timeout or ceiling of the settings sections may take.
pub const SETTINGS_MIN_VALUE: u64 = 1;
/// Largest duration, in seconds, a timeout, TTL or interval of the settings sections may take (one year):
/// larger values would overflow `Instant` and `Duration` arithmetic.
pub const SETTINGS_MAX_SECONDS: u64 = 365 * 24 * 60 * 60;
