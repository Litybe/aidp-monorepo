use std::time::Duration;

pub const USAGE_SUBCOMMAND: &str = "usage";
pub const JSON_FLAG: &str = "--json";
pub const PROVIDER_FLAG: &str = "--provider";
pub const PROVIDER_FLAG_PREFIX: &str = "--provider=";
pub const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_ERROR_CHARS: usize = 200;
pub const ANTHROPIC_PROVIDER: &str = "anthropic";
pub const SESSION_WINDOW_LABEL: &str = "Current session";
pub const WEEK_WINDOW_LABEL: &str = "Current week";
pub const DEFAULT_GROUP_NAME: &str = "Account limits";
pub const PERCENT_SCALE: f64 = 100.0;
pub const EMPTY_MESSAGE: &str = "hermes usage returned nothing";
pub const TIMEOUT_MESSAGE: &str = "hermes usage timed out";
/// Windows process flag that keeps `hermes usage` from opening a console window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
