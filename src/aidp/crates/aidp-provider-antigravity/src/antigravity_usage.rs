//! The quota of an `agy` install: `agy usage --json` run once and parsed.

use std::time::Duration;

use aidp_agents::{parse_reset_time, QuotaGroup, QuotaReport, QuotaWindow, UsageLevel};
use aidp_provider_stdio::models::enums::usage_error::UsageError;
use aidp_provider_stdio::streams::run_usage;
use aidp_util::text::first_line;
use serde_json::Value;

const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ERROR_CHARS: usize = 200;
const EMPTY_MESSAGE: &str = "agy usage returned nothing";

/// Parses the JSON `agy usage --json` prints; a failure carries the message the CLI printed.
pub fn parse_usage(output: &str) -> QuotaReport {
    let Ok(root) = serde_json::from_str::<Value>(output) else {
        return QuotaReport::failed(error_line(output));
    };
    let Some(groups) = root
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
    else {
        let reply = root
            .get("response")
            .and_then(Value::as_str)
            .unwrap_or(output);
        return QuotaReport::failed(error_line(reply));
    };
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_string();
    let groups = groups
        .iter()
        .map(|group| QuotaGroup {
            name: text(group, "name"),
            windows: group["buckets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|bucket| {
                    let remaining_fraction = bucket["remaining_fraction"].as_f64()?;
                    Some(QuotaWindow {
                        id: text(bucket, "id"),
                        label: text(bucket, "name"),
                        window: text(bucket, "window"),
                        remaining_fraction,
                        level: UsageLevel::of_used(1.0 - remaining_fraction),
                        reset_at: bucket["reset_time"].as_str().and_then(parse_reset_time),
                    })
                })
                .collect(),
        })
        .collect();
    QuotaReport {
        groups,
        ..QuotaReport::default()
    }
}

/// Runs `program usage --json` with `env` and parses it; a spawn failure or timeout is an error report.
/// What was printed counts even when the CLI lingers past the limit.
pub fn read_usage(program: &std::path::Path, env: &[(String, String)]) -> QuotaReport {
    match run_usage(program, &["usage", "--json"], env, USAGE_TIMEOUT) {
        Err(UsageError::Launch(error)) => QuotaReport::failed(format!("agy usage: {error}")),
        Err(UsageError::TimedOut { stdout }) if stdout.is_empty() => {
            QuotaReport::failed("agy usage timed out")
        }
        Ok(stdout) | Err(UsageError::TimedOut { stdout } | UsageError::Failed { stdout }) => {
            parse_usage(&stdout)
        }
    }
}

fn error_line(text: &str) -> String {
    first_line(text, EMPTY_MESSAGE, MAX_ERROR_CHARS)
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_usage_tests.rs"]
mod tests;
