//! Upper bounds of the numeric settings; the accessors clamp to them and the settings API reports them.

pub const MAX_SECONDS: u64 = 604_800;
pub const MAX_HOOK_DEADLINE_SECONDS: u64 = 30;
pub const MAX_MILLIS: u64 = 604_800_000;
pub const MAX_MINUTES: u64 = 10_080;
pub const MAX_DAYS: u64 = 36_500;
pub const MAX_COUNT: u64 = 10_000;
pub const MAX_SIZE: u64 = 1_099_511_627_776;
pub const MAX_WEIGHT: f64 = 1000.0;
pub const MIN_WEIGHT: f64 = 0.0;
pub const MIN_ZERO: u64 = 0;
pub const MIN_FILE_BYTES: u64 = 65_536;
pub const MIN_CHARS: u64 = 200;
pub const MIN_BUSY_MILLIS: u64 = 100;
pub const MIN_CACHE_BYTES: u64 = 1_048_576;
pub const MIN_CONNECT_SECONDS: u64 = 2;
pub const MIN_TIMEOUT_SECONDS: u64 = 5;
pub const MIN_LONG_READ_SECONDS: u64 = 30;
pub const MAX_RATIO: f64 = 1.0;
pub const SECONDS_PER_MINUTE: u64 = 60;
