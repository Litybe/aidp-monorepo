use crate::lenient_body::lenient;
use serde::Deserialize;
use serde_json::Value;

/// What the daemon reads of `aidp doctor`, which may be another build: a mistyped field reads as
/// absent.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DoctorProbeReport {
    #[serde(deserialize_with = "lenient")]
    pub checks: Vec<Value>,
    #[serde(deserialize_with = "lenient")]
    pub ok: bool,
}
