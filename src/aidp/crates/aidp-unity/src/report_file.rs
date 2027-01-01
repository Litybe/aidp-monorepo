//! Writes `unity-tests-<platform>.json` into the output folder.

use crate::error::UnityError;
use crate::models::constants::bridge::JSON_EXTENSION;
use crate::models::constants::report::REPORT_FILE_PREFIX;
use crate::models::enums::TestPlatform;
use crate::models::PlatformReport;
use std::path::{Path, PathBuf};

pub fn report_path(out_dir: &Path, platform: TestPlatform) -> PathBuf {
    out_dir.join(format!(
        "{REPORT_FILE_PREFIX}{}.{JSON_EXTENSION}",
        platform.as_str()
    ))
}

/// Creates the folder when needed and returns the written path.
pub fn write_report(out_dir: &Path, report: &PlatformReport) -> Result<PathBuf, UnityError> {
    std::fs::create_dir_all(out_dir)?;
    let path = report_path(out_dir, report.platform);
    std::fs::write(&path, serde_json::to_string_pretty(report)?)?;
    Ok(path)
}
