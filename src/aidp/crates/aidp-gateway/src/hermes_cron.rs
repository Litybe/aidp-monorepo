//! Read-only view of the Hermes scheduled jobs, taken from the cron store Hermes keeps on disk.

use crate::models::constants::hermes_cron::*;
use crate::models::enums::hermes_cron_error::HermesCronError;
use aidp_agents::config::HERMES_PROGRAM;
use aidp_api_types::HermesCronJob;
use aidp_core::bounded_process::run_bounded;
use aidp_core::models::process::ProcessSpec;
use aidp_util::env::HERMES_BIN_ENV;
use aidp_util::identifier::{is_identifier_character, is_path_segment};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use tracing::warn;

/// `$HERMES_HOME/cron/jobs.json`, `%LOCALAPPDATA%/hermes/cron/jobs.json`, else `~/.hermes/cron/jobs.json`.
pub fn jobs_path() -> Option<PathBuf> {
    aidp_gateway_base::hermes_home::find_file(&PathBuf::from(CRON_DIR).join(JOBS_FILE))
}

fn text(job: &Value, key: &str) -> Option<String> {
    job.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// The jobs of a `jobs.json` text, in file order; id-less entries are skipped.
pub fn parse_jobs(raw: &str) -> serde_json::Result<Vec<HermesCronJob>> {
    let root = serde_json::from_str::<Value>(raw)?;
    Ok(root
        .get("jobs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|job| {
            let id = text(job, "id")?;
            Some(HermesCronJob {
                name: text(job, "name").unwrap_or_else(|| id.clone()),
                id,
                schedule: text(job, "schedule_display").unwrap_or_default(),
                enabled: job.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                state: text(job, "state").unwrap_or_default(),
                next_run_at: text(job, "next_run_at"),
                last_run_at: text(job, "last_run_at"),
                last_status: text(job, "last_status"),
            })
        })
        .collect())
}

/// The Hermes scheduled jobs; empty when Hermes has no cron store, or with a warning when the
/// store cannot be read.
pub fn list_jobs() -> Vec<HermesCronJob> {
    let Some(path) = jobs_path() else {
        return Vec::new();
    };
    std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|raw| parse_jobs(&raw).map_err(|error| error.to_string()))
        .unwrap_or_else(|error| {
            warn!("cannot read {}: {error}", path.display());
            Vec::new()
        })
}

/// A job id Hermes can take as one argument: short, alphanumeric plus `-_.`, never starting with `-`.
pub fn is_valid_id(id: &str) -> bool {
    is_path_segment(id)
        && id.len() <= MAX_ID_LEN
        && !id.starts_with('-')
        && id.chars().all(is_identifier_character)
}

/// `AIDP_HERMES_BIN` when set; `Some(None)` when it is not an absolute path to a file.
fn hermes_override() -> Option<Option<PathBuf>> {
    let path = std::env::var(HERMES_BIN_ENV)
        .ok()
        .filter(|path| !path.is_empty())?;
    Some(Some(PathBuf::from(path)).filter(|p| p.is_absolute() && p.is_file()))
}

fn hermes_binary() -> Option<PathBuf> {
    hermes_override().unwrap_or_else(|| aidp_core::program::resolve_program(HERMES_PROGRAM))
}

/// Runs `hermes cron pause|resume <id>` without a shell, bounded by a timeout, then rereads the job.
pub fn set_enabled(id: &str, enabled: bool) -> Result<HermesCronJob, HermesCronError> {
    if !is_valid_id(id) {
        return Err(HermesCronError::InvalidId);
    }
    if !list_jobs().iter().any(|job| job.id == id) {
        return Err(HermesCronError::NotFound);
    }
    let action = if enabled { "resume" } else { "pause" };
    if let Some(runner) = aidp_core::host_runner::installed() {
        let program = match hermes_override() {
            Some(path) => path
                .ok_or_else(|| HermesCronError::Unavailable(NO_HERMES_MESSAGE.to_string()))?
                .to_string_lossy()
                .into_owned(),
            None => HERMES_PROGRAM.to_string(),
        };
        let spec = ProcessSpec::new(program).args([CRON_ARG, action, id]);
        let output = runner
            .output(&spec)
            .map_err(|error| HermesCronError::Unavailable(error.to_string()))?;
        if !output.status.success() {
            return Err(HermesCronError::Failed(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }
    } else {
        let binary = hermes_binary()
            .ok_or_else(|| HermesCronError::Unavailable(NO_HERMES_MESSAGE.to_string()))?;
        let output = run_bounded(
            Command::new(binary).args([CRON_ARG, action, id]),
            Duration::from_millis(COMMAND_TIMEOUT_MS),
        )
        .map_err(|error| HermesCronError::Unavailable(error.to_string()))?;
        if output.timed_out() {
            return Err(HermesCronError::TimedOut);
        }
        if !output.success() {
            return Err(HermesCronError::Failed(
                output.stderr_text().trim().to_string(),
            ));
        }
    }
    list_jobs()
        .into_iter()
        .find(|job| job.id == id)
        .ok_or(HermesCronError::NotFound)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_cron_tests.rs"]
mod tests;
