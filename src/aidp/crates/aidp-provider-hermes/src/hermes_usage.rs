//! The account limits of a Hermes provider: `hermes usage --provider <p> --json` run once and parsed.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;

use aidp_agents::{
    parse_reset_time, QuotaGroup, QuotaReport, QuotaSubscription, QuotaWindow, RateLimitWindow,
    UsageLevel,
};
use serde_json::Value;

use crate::models::constants::hermes_usage::{
    ANTHROPIC_PROVIDER, DEFAULT_GROUP_NAME, EMPTY_MESSAGE, JSON_FLAG, MAX_ERROR_CHARS,
    PERCENT_SCALE, PROVIDER_FLAG, PROVIDER_FLAG_PREFIX, SESSION_WINDOW_LABEL, TIMEOUT_MESSAGE,
    USAGE_SUBCOMMAND, USAGE_TIMEOUT, WEEK_WINDOW_LABEL,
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

/// Parses the JSON `hermes usage --json` prints; `None` when it printed nothing.
pub fn parse_usage(output: &str) -> Option<QuotaReport> {
    if output.trim().is_empty() {
        return None;
    }
    let Ok(root) = serde_json::from_str::<Value>(output) else {
        return Some(QuotaReport::failed(first_line(output)));
    };
    let windows = root["windows"].as_array().cloned().unwrap_or_default();
    let reset = |window: &Value| window["resets_at"].as_str().and_then(parse_reset_time);
    let remaining = |window: &Value| {
        window["used_percent"]
            .as_f64()
            .map(|used| (1.0 - used / PERCENT_SCALE).clamp(0.0, 1.0))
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
    let claude_window = |label: &str| {
        let window = windows.iter().find(|window| window["label"] == label)?;
        Some(RateLimitWindow {
            utilization: window["used_percent"].as_f64()? / PERCENT_SCALE,
            resets_at: chrono::DateTime::parse_from_rfc3339(window["resets_at"].as_str()?)
                .ok()?
                .timestamp(),
        })
    };
    let subscription = (root["provider"] == ANTHROPIC_PROVIDER).then(|| QuotaSubscription {
        five_hour: claude_window(SESSION_WINDOW_LABEL),
        seven_day: claude_window(WEEK_WINDOW_LABEL),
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
) -> Option<QuotaReport> {
    let mut command = Command::new(program);
    command.arg(USAGE_SUBCOMMAND);
    if let Some(provider) = provider {
        command.args([PROVIDER_FLAG, provider]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(crate::models::constants::hermes_usage::CREATE_NO_WINDOW);
    }
    let spawned = command
        .arg(JSON_FLAG)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return Some(QuotaReport::failed(format!("hermes usage: {error}"))),
    };
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        let _ = sender.send(text);
    });
    let Ok(text) = receiver.recv_timeout(USAGE_TIMEOUT) else {
        let _ = child.kill();
        let _ = child.wait();
        return Some(QuotaReport::failed(TIMEOUT_MESSAGE));
    };
    let succeeded = child.wait().is_ok_and(|status| status.success());
    succeeded.then(|| parse_usage(&text)).flatten()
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
