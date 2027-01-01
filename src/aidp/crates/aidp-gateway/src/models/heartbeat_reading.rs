use crate::lenient_body::lenient;
use serde::Deserialize;

/// What the doctor reads of a Unity heartbeat; a mistyped field reads as absent.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct HeartbeatReading {
    #[serde(deserialize_with = "lenient")]
    pub at: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub stale_after_seconds: Option<i64>,
}
