use serde::Deserialize;

/// One event of the daemon terminal stream, as it is spelled on the wire.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum WireEvent {
    Data { b64: String },
    Exit { code: Option<i64> },
}
