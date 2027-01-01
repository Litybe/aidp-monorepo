use crate::models::capture_file::CaptureFile;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The captures of the latest playtest; `id` and `passed` are `null` without one.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CaptureList {
    pub id: Option<String>,
    pub passed: Value,
    pub files: Vec<CaptureFile>,
}
