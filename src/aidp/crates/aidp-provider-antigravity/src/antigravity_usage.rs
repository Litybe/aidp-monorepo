//! The quota of an `agy` install: `agy usage --json` run once and parsed.

use std::process::Command;
use std::time::Duration;

use aidp_agents::{parse_reset_time, QuotaGroup, QuotaReport, QuotaWindow, UsageLevel};
use aidp_core::bounded_process::run_bounded;
use serde_json::Value;

const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ERROR_CHARS: usize = 200;

/// Parses the JSON `agy usage --json` prints; a failure carries the message the CLI printed.
pub fn parse_usage(output: &str) -> QuotaReport {
    let Ok(root) = serde_json::from_str::<Value>(output) else {
        return QuotaReport::failed(first_line(output));
    };
    let Some(groups) = root
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
    else {
        let reply = root
            .get("response")
            .and_then(Value::as_str)
            .unwrap_or(output);
        return QuotaReport::failed(first_line(reply));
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
    let mut command = Command::new(program);
    command
        .args(["usage", "--json"])
        .envs(env.iter().map(|(name, value)| (name, value)));
    match run_bounded(&mut command, USAGE_TIMEOUT) {
        Err(error) => QuotaReport::failed(format!("agy usage: {error}")),
        Ok(output) if output.timed_out() && output.stdout.is_empty() => {
            QuotaReport::failed("agy usage timed out")
        }
        Ok(output) => parse_usage(&output.stdout_text()),
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or("agy usage returned nothing")
        .chars()
        .take(MAX_ERROR_CHARS)
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_usage_tests.rs"]
mod tests;
