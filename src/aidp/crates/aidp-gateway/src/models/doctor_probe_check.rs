use crate::lenient_body::lenient;
use serde::Deserialize;

/// One check of `aidp doctor`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct DoctorProbeCheck {
    #[serde(deserialize_with = "lenient")]
    pub name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub ok: Option<bool>,
}
