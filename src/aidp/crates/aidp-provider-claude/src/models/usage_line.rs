use super::usage_message::UsageMessage;
use serde::Deserialize;

/// One transcript line read for its usage only.
#[derive(Deserialize)]
pub struct UsageLine {
    #[serde(default)]
    pub message: Option<UsageMessage>,
}
