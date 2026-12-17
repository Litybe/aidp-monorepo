//! Read-only view of the Hermes scheduled jobs, taken from the cron store Hermes keeps on disk.

use crate::models::constants::hermes_cron::*;
use aidp_api_types::HermesCronJob;
use serde_json::Value;
use std::path::PathBuf;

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

#[cfg(test)]
#[path = "../tests/unit/hermes_cron_tests.rs"]
mod tests;
