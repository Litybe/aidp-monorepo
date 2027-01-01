//! The account limits of a Hermes provider: `hermes usage --provider <p> --json` run once and parsed.

use aidp_agents::models::constants::child_process::{MAX_ERROR_CHARS, USAGE_TIMEOUT};
use aidp_agents::models::constants::provider_config::{PROVIDER_FLAG, PROVIDER_FLAG_PREFIX};
use aidp_util::text::PERCENT;
use std::path::Path;

use aidp_agents::{
    models::rate_limit_window::RateLimitWindow, parse_reset_time, QuotaGroup, QuotaReport,
    QuotaSubscription, QuotaWindow,
};
use aidp_api_types::UsageLevel;
use aidp_provider_stdio::models::enums::usage_error::UsageError;
use aidp_provider_stdio::streams::run_usage;
use aidp_util::text::first_line;
use serde_json::Value;

use crate::lenient::read;
use crate::models::constants::hermes_usage::{
    ANTHROPIC_PROVIDER, DEFAULT_GROUP_NAME, EMPTY_MESSAGE, PAST_ONE_PERCENT,
    SAME_WINDOW_TOLERANCE_SECS, SESSION_WINDOW_LABEL, SESSION_WINDOW_SECS, TIMEOUT_MESSAGE,
    USAGE_SUBCOMMAND, WEEK_WINDOW_LABEL, WEEK_WINDOW_SECS,
};
use crate::models::hermes_usage_output::HermesUsageOutput;
use crate::models::hermes_usage_window::HermesUsageWindow;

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

fn epoch_seconds(instant: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(instant)
        .ok()
        .map(|instant| instant.timestamp())
}

/// The used percent of an Anthropic window. Hermes prints a real 1 % as 100 %, and usage only grows
/// within a window: 100 % is kept only when `known` already put this same window past 1 %.
fn anthropic_used_percent(
    window: &HermesUsageWindow,
    known: Option<&QuotaSubscription>,
) -> Option<f64> {
    let used = window.used_percent?;
    let known_window = match window.label.as_deref() {
        Some(SESSION_WINDOW_LABEL) => known.and_then(|known| known.five_hour.as_ref()),
        Some(WEEK_WINDOW_LABEL) => known.and_then(|known| known.seven_day.as_ref()),
        _ => return Some(used),
    };
    let past_one_percent = known_window.is_some_and(|known| {
        known.utilization >= PAST_ONE_PERCENT
            && window
                .resets_at
                .as_deref()
                .and_then(epoch_seconds)
                .is_some_and(|resets_at| {
                    resets_at.abs_diff(known.resets_at) <= SAME_WINDOW_TOLERANCE_SECS
                })
    });
    Some(if used == PERCENT && !past_one_percent {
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
        return Some(QuotaReport::failed(first_line(
            output,
            EMPTY_MESSAGE,
            MAX_ERROR_CHARS,
        )));
    };
    let root = read::<HermesUsageOutput>(&root);
    let windows: Vec<HermesUsageWindow> = root.windows.iter().map(read).collect();
    let reset = |window: &HermesUsageWindow| window.resets_at.as_deref().and_then(parse_reset_time);
    let is_anthropic = root.provider.as_deref() == Some(ANTHROPIC_PROVIDER);
    let used_percent = |window: &HermesUsageWindow| {
        if is_anthropic {
            anthropic_used_percent(window, known)
        } else {
            window.used_percent
        }
    };
    let remaining = |window: &HermesUsageWindow| {
        used_percent(window).map(|used| (1.0 - used / PERCENT).clamp(0.0, 1.0))
    };
    let quota_windows = windows
        .iter()
        .filter_map(|window| {
            let label = window.label.clone()?;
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
        let window = windows
            .iter()
            .find(|window| window.label.as_deref() == Some(label))?;
        Some(RateLimitWindow {
            utilization: used_percent(window)? / PERCENT,
            resets_at: window
                .resets_at
                .as_deref()
                .and_then(epoch_seconds)
                .or_else(|| Some(epoch_seconds(root.fetched_at.as_deref()?)? + length_secs))?,
        })
    };
    let subscription = is_anthropic.then(|| QuotaSubscription {
        five_hour: claude_window(SESSION_WINDOW_LABEL, SESSION_WINDOW_SECS),
        seven_day: claude_window(WEEK_WINDOW_LABEL, WEEK_WINDOW_SECS),
    });
    let name = root.title.as_deref().unwrap_or(DEFAULT_GROUP_NAME);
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
    let mut args = vec![USAGE_SUBCOMMAND];
    if let Some(provider) = provider {
        args.extend([PROVIDER_FLAG, provider]);
    }
    args.push("--json");
    match run_usage(program, &args, env, USAGE_TIMEOUT) {
        Err(UsageError::Launch(error)) => {
            Some(QuotaReport::failed(format!("hermes usage: {error}")))
        }
        Err(UsageError::TimedOut { .. }) => Some(QuotaReport::failed(TIMEOUT_MESSAGE)),
        Err(UsageError::Failed { .. }) => None,
        Ok(stdout) => parse_usage(&stdout, known),
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_usage_tests.rs"]
mod tests;
