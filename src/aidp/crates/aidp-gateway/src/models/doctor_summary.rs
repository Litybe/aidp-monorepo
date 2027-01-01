use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Envelope reported by `doctor_json`: the `aidp doctor` verdict, reduced to
/// what `GET /api/health` needs. `checks` is the total count of checks the
/// probe ran; `failing` names the ones that came back not-ok. `error` is
/// `null` in the serialized JSON when the probe succeeded.
#[derive(Serialize, Deserialize)]
pub struct DoctorSummary {
    pub ok: bool,
    pub checks: usize,
    pub failing: Vec<String>,
    pub error: Option<String>,
}

impl DoctorSummary {
    /// A summary reported when the doctor probe could not produce one at
    /// all: zero checks, nothing failing, `error` naming why.
    pub fn unavailable(error: &str) -> Self {
        DoctorSummary {
            ok: false,
            checks: 0,
            failing: Vec::new(),
            error: Some(error.to_string()),
        }
    }

    /// Serialize to the same `Value` shape `doctor_json` has always
    /// returned, so callers reading it as a `serde_json::Value` see no
    /// difference.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}
