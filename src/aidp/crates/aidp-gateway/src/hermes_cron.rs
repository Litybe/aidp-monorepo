//! Read-only view of the Hermes scheduled jobs, taken from the cron store Hermes keeps on disk.

use crate::models::constants::hermes_cron::*;
use crate::models::enums::hermes_cron_error::HermesCronError;
use aidp_api_types::HermesCronJob;
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// `%LOCALAPPDATA%/hermes/cron/jobs.json`, else `~/.hermes/cron/jobs.json`; `None` when neither exists.
pub fn jobs_path() -> Option<PathBuf> {
    let local = std::env::var_os(LOCAL_APP_DATA_ENV).map(|dir| PathBuf::from(dir).join(HERMES_DIR));
    let home = std::env::var_os(USER_PROFILE_ENV)
        .or_else(|| std::env::var_os(HOME_ENV))
        .map(|dir| PathBuf::from(dir).join(HERMES_HOME_DIR));
    [local, home]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(CRON_DIR).join(JOBS_FILE))
        .find(|path| path.is_file())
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
    let binary = hermes_binary()
        .ok_or_else(|| HermesCronError::Unavailable(NO_HERMES_MESSAGE.to_string()))?;
    let action = if enabled { RESUME_ARG } else { PAUSE_ARG };
    let mut child = Command::new(binary)
        .args([CRON_ARG, action, id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| HermesCronError::Unavailable(error.to_string()))?;
    let deadline = Instant::now() + Duration::from_millis(COMMAND_TIMEOUT_MS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(POLL_INTERVAL_MS))
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(HermesCronError::TimedOut);
            }
            Err(error) => return Err(HermesCronError::Failed(error.to_string())),
        }
    };
    if !status.success() {
        let mut detail = String::new();
        if let Some(mut stderr) = child.stderr.take() {
            let _ = stderr.read_to_string(&mut detail);
        }
        return Err(HermesCronError::Failed(detail.trim().to_string()));
    }
    list_jobs()
        .into_iter()
        .find(|job| job.id == id)
        .ok_or(HermesCronError::NotFound)
}

#[cfg(test)]
#[path = "../tests/unit/hermes_cron_tests.rs"]
mod tests;
