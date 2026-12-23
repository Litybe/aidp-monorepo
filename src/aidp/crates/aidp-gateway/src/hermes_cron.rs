//! Read-only view of the Hermes scheduled jobs, taken from the cron store Hermes keeps on disk.

use crate::models::constants::hermes_cron::*;
use crate::models::enums::hermes_cron_error::HermesCronError;
use aidp_api_types::HermesCronJob;
use aidp_core::bounded_process::run_bounded;
use serde_json::Value;
use std::path::PathBuf;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

static CRON_RUNNER: OnceLock<Mutex<Option<Arc<dyn ProcessRunner>>>> = OnceLock::new();

/// Restores the previous `hermes cron` runner override on drop.
pub struct RunnerGuard {
    previous: Option<Arc<dyn ProcessRunner>>,
}

impl Drop for RunnerGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = CRON_RUNNER.get_or_init(|| Mutex::new(None)).lock() {
            *slot = self.previous.take();
        }
    }
}

/// Installs `runner` for `hermes cron pause|resume` calls until the guard drops.
pub fn install_runner(runner: Arc<dyn ProcessRunner>) -> RunnerGuard {
    let previous = CRON_RUNNER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut slot| slot.replace(runner));
    RunnerGuard { previous }
}

fn installed_runner() -> Option<Arc<dyn ProcessRunner>> {
    CRON_RUNNER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
}

/// `$HERMES_HOME/cron/jobs.json`, `%LOCALAPPDATA%/hermes/cron/jobs.json`, else `~/.hermes/cron/jobs.json`.
pub fn jobs_path() -> Option<PathBuf> {
    crate::hermes_home::find_file(&PathBuf::from(CRON_DIR).join(JOBS_FILE))
}

fn text(job: &Value, key: &str) -> Option<String> {
    job.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// The jobs of a `jobs.json` text, in file order; unreadable or id-less entries are skipped.
pub fn parse_jobs(raw: &str) -> Vec<HermesCronJob> {
    let Ok(root) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    root.get(JOBS_KEY)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|job| {
            let id = text(job, ID_KEY)?;
            Some(HermesCronJob {
                name: text(job, NAME_KEY).unwrap_or_else(|| id.clone()),
                id,
                schedule: text(job, SCHEDULE_DISPLAY_KEY).unwrap_or_default(),
                enabled: job
                    .get(ENABLED_KEY)
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
                state: text(job, STATE_KEY).unwrap_or_default(),
                next_run_at: text(job, NEXT_RUN_KEY),
                last_run_at: text(job, LAST_RUN_KEY),
                last_status: text(job, LAST_STATUS_KEY),
            })
        })
        .collect()
}

/// The Hermes scheduled jobs; empty when Hermes has no cron store.
pub fn list_jobs() -> Vec<HermesCronJob> {
    jobs_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|raw| parse_jobs(&raw))
        .unwrap_or_default()
}

/// A job id Hermes can take as one argument: short, alphanumeric plus `-_.`, never starting with `-`.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ID_EXTRA_CHARS.contains(c))
}

fn hermes_binary() -> Option<PathBuf> {
    match std::env::var(HERMES_BIN_ENV) {
        Ok(path) if !path.is_empty() => {
            Some(PathBuf::from(path)).filter(|p| p.is_absolute() && p.is_file())
        }
        _ => aidp_core::program::resolve_program(HERMES_PROGRAM),
    }
}

/// Runs `hermes cron pause|resume <id>` without a shell, bounded by a timeout, then rereads the job.
pub fn set_enabled(id: &str, enabled: bool) -> Result<HermesCronJob, HermesCronError> {
    if !is_valid_id(id) {
        return Err(HermesCronError::InvalidId);
    }
    if !list_jobs().iter().any(|job| job.id == id) {
        return Err(HermesCronError::NotFound);
    }
    let action = if enabled { RESUME_ARG } else { PAUSE_ARG };
    if let Some(runner) = installed_runner() {
        let spec = ProcessSpec::new(HERMES_PROGRAM).args([CRON_ARG, action, id]);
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
