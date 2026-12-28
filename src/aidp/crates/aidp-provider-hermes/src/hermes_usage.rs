//! The account limits of a Hermes provider: `hermes usage --provider <p> --json` run once and parsed.

use std::path::Path;
use std::process::Command;

use aidp_agents::{
    parse_reset_time, QuotaGroup, QuotaReport, QuotaSubscription, QuotaWindow, RateLimitWindow,
    UsageLevel,
};
use aidp_core::bounded_process::run_bounded;
use serde_json::Value;

use crate::models::constants::hermes_usage::{
    ANTHROPIC_PROVIDER, DEFAULT_GROUP_NAME, EMPTY_MESSAGE, JSON_FLAG, MAX_ERROR_CHARS,
    PAST_ONE_PERCENT, PERCENT_SCALE, PROVIDER_FLAG, PROVIDER_FLAG_PREFIX,
    SAME_WINDOW_TOLERANCE_SECS, SESSION_WINDOW_LABEL, SESSION_WINDOW_SECS, TIMEOUT_MESSAGE,
    USAGE_SUBCOMMAND, USAGE_TIMEOUT, WEEK_WINDOW_LABEL, WEEK_WINDOW_SECS,
};

/// The value of `--provider` (or `--provider=`) in the entry's fixed arguments.
pub fn provider_flag(args: &[String]) -> Option<&str> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == PROVIDER_FLAG {
            return iter.next().map(String::as_str);
        }
        if let Some(value) = arg.strip_prefix(PROVIDER_FLAG_PREFIX) {
            return Some(value);
        }
    }
    None
}

fn epoch_seconds(value: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value.as_str()?)
        .ok()
        .map(|instant| instant.timestamp())
}

/// The used percent of an Anthropic window. Hermes prints a real 1 % as 100 %, and usage only grows
/// within a window: 100 % is kept only when `known` already put this same window past 1 %.
fn anthropic_used_percent(window: &Value, known: Option<&QuotaSubscription>) -> Option<f64> {
    let used = window["used_percent"].as_f64()?;
    let known_window = match window["label"].as_str() {
        Some(SESSION_WINDOW_LABEL) => known.and_then(|known| known.five_hour.as_ref()),
        Some(WEEK_WINDOW_LABEL) => known.and_then(|known| known.seven_day.as_ref()),
        _ => return Some(used),
    };
    let past_one_percent = known_window.is_some_and(|known| {
        known.utilization >= PAST_ONE_PERCENT
            && epoch_seconds(&window["resets_at"]).is_some_and(|resets_at| {
                resets_at.abs_diff(known.resets_at) <= SAME_WINDOW_TOLERANCE_SECS
            })
    });
    Some(if used == PERCENT_SCALE && !past_one_percent {
        1.0
    } else {
        used
    })
}

/// Parses the JSON `hermes usage --json` prints; `None` when it printed nothing. A subscription
/// window just reset has no `resets_at`: it is given its full length from `fetched_at`.
pub fn parse_usage(output: &str, known: Option<&QuotaSubscription>) -> Option<QuotaReport> {
    if output.trim().is_empty() {
        return None;
    }
    let Ok(root) = serde_json::from_str::<Value>(output) else {
        return Some(QuotaReport::failed(first_line(output)));
    };
    let windows = root["windows"].as_array().cloned().unwrap_or_default();
    let reset = |window: &Value| window["resets_at"].as_str().and_then(parse_reset_time);
    let is_anthropic = root["provider"] == ANTHROPIC_PROVIDER;
    let used_percent = |window: &Value| {
        if is_anthropic {
            anthropic_used_percent(window, known)
        } else {
            window["used_percent"].as_f64()
        }
    };
    let remaining = |window: &Value| {
        used_percent(window).map(|used| (1.0 - used / PERCENT_SCALE).clamp(0.0, 1.0))
    };
    let quota_windows = windows
        .iter()
        .filter_map(|window| {
            let label = window["label"].as_str()?.to_string();
            let remaining_fraction = remaining(window)?;
            Some(QuotaWindow {
                id: label.clone(),
                label: label.clone(),
                window: label,
                remaining_fraction,
                level: UsageLevel::of_used(1.0 - remaining_fraction),
                reset_at: reset(window),
            })
        })
        .collect::<Vec<_>>();
    let claude_window = |label: &str, length_secs: i64| {
        let window = windows.iter().find(|window| window["label"] == label)?;
        Some(RateLimitWindow {
            utilization: used_percent(window)? / PERCENT_SCALE,
            resets_at: epoch_seconds(&window["resets_at"])
                .or_else(|| Some(epoch_seconds(&root["fetched_at"])? + length_secs))?,
        })
    };
    let subscription = is_anthropic.then(|| QuotaSubscription {
        five_hour: claude_window(SESSION_WINDOW_LABEL, SESSION_WINDOW_SECS),
        seven_day: claude_window(WEEK_WINDOW_LABEL, WEEK_WINDOW_SECS),
    });
    let name = root["title"].as_str().unwrap_or(DEFAULT_GROUP_NAME);
    Some(QuotaReport {
        groups: vec![QuotaGroup {
            name: name.to_string(),
            windows: quota_windows,
        }],
        subscription,
        ..QuotaReport::default()
    })
}

/// Runs `program usage [--provider p] --json` with `env`; `None` on a non-zero exit or no output.
pub fn read_usage(
    program: &Path,
    provider: Option<&str>,
    env: &[(String, String)],
    known: Option<&QuotaSubscription>,
) -> Option<QuotaReport> {
    let mut command = Command::new(program);
    command.arg(USAGE_SUBCOMMAND);
    if let Some(provider) = provider {
        command.args([PROVIDER_FLAG, provider]);
    }
    command
        .arg(JSON_FLAG)
        .envs(env.iter().map(|(name, value)| (name, value)));
    match run_bounded(&mut command, USAGE_TIMEOUT) {
        Err(error) => Some(QuotaReport::failed(format!("hermes usage: {error}"))),
        Ok(output) if output.timed_out() => Some(QuotaReport::failed(TIMEOUT_MESSAGE)),
        Ok(output) if output.success() => parse_usage(&output.stdout_text(), known),
        Ok(_) => None,
    }
}

fn first_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or(EMPTY_MESSAGE)
        .chars()
        .take(MAX_ERROR_CHARS)
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/hermes_usage_tests.rs"]
mod tests;
