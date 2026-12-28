use aidp_agents::{QuotaSubscription, RateLimitWindow};

use super::{parse_usage, provider_flag};

const ANTHROPIC: &str = include_str!("../fixtures/usage/anthropic.json");
const ANTIGRAVITY: &str = include_str!("../fixtures/usage/antigravity.json");
const JUST_RESET: &str = include_str!("../fixtures/usage/anthropic_just_reset.json");
const AT_HUNDRED: &str = include_str!("../fixtures/usage/anthropic_at_hundred.json");
const SESSION_RESET_SECS: i64 = 1_798_488_000;
const WEEK_RESET_SECS: i64 = 1_799_067_600;
const FETCHED_AT_SECS: i64 = 1_798_218_610;

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn anthropic_windows_feed_the_subscription() {
    let report = parse_usage(ANTHROPIC, None).expect("report");
    let windows = &report.groups[0].windows;
    assert_eq!(windows.len(), 2);
    assert!((windows[0].remaining_fraction - 0.34).abs() < 1e-9);
    let subscription = report.subscription.expect("subscription");
    let five_hour = subscription.five_hour.expect("five hour");
    assert!((five_hour.utilization - 0.66).abs() < 1e-9);
    assert_eq!(five_hour.resets_at, 1_796_569_800);
    assert!((subscription.seven_day.expect("seven day").utilization - 0.19).abs() < 1e-9);
}

#[test]
fn a_window_just_reset_runs_its_full_length_from_the_reading() {
    let report = parse_usage(JUST_RESET, None).expect("report");
    let subscription = report.subscription.expect("subscription");
    let five_hour = subscription.five_hour.expect("five hour");
    assert_eq!(five_hour.utilization, 0.0);
    assert_eq!(five_hour.resets_at, FETCHED_AT_SECS + 5 * 3600);
    let seven_day = subscription.seven_day.expect("seven day");
    assert_eq!(seven_day.resets_at, FETCHED_AT_SECS + 7 * 86_400);
}

fn known(utilization: f64, session_reset: i64, week_reset: i64) -> QuotaSubscription {
    let window = |resets_at| {
        Some(RateLimitWindow {
            utilization,
            resets_at,
        })
    };
    QuotaSubscription {
        five_hour: window(session_reset),
        seven_day: window(week_reset),
    }
}

/// The session and week utilization read from a 100 % report, after checking the shown windows agree.
fn read_at_hundred(known: Option<&QuotaSubscription>) -> (f64, f64) {
    let report = parse_usage(AT_HUNDRED, known).expect("report");
    let subscription = report.subscription.expect("subscription");
    let session = subscription.five_hour.expect("five hour").utilization;
    let week = subscription.seven_day.expect("seven day").utilization;
    let shown = &report.groups[0].windows;
    assert!((shown[0].remaining_fraction - (1.0 - session)).abs() < 1e-9);
    assert!((shown[1].remaining_fraction - (1.0 - week)).abs() < 1e-9);
    (session, week)
}

#[test]
fn a_hundred_percent_at_the_start_of_a_window_is_one_percent() {
    assert_eq!(read_at_hundred(None), (0.01, 0.01));
    for utilization in [0.0, 0.01] {
        let known = known(utilization, SESSION_RESET_SECS, WEEK_RESET_SECS);
        assert_eq!(read_at_hundred(Some(&known)), (0.01, 0.01));
    }
}

#[test]
fn a_hundred_percent_in_a_window_already_used_is_kept() {
    for utilization in [0.02, 0.99, 1.0] {
        let known = known(utilization, SESSION_RESET_SECS - 1, WEEK_RESET_SECS);
        assert_eq!(read_at_hundred(Some(&known)), (1.0, 1.0));
    }
}

#[test]
fn a_full_previous_window_does_not_fill_the_next_one() {
    let known = known(1.0, SESSION_RESET_SECS - 5 * 3600, WEEK_RESET_SECS);
    assert_eq!(read_at_hundred(Some(&known)), (0.01, 1.0));
}

#[test]
fn other_providers_have_no_subscription() {
    let report = parse_usage(ANTIGRAVITY, None).expect("report");
    assert!(report.subscription.is_none());
    assert_eq!(report.groups[0].windows.len(), 2);
}

#[test]
fn empty_output_is_no_report_and_garbage_is_an_error() {
    assert!(parse_usage("  \n", None).is_none());
    assert!(parse_usage("boom", None).expect("report").error.is_some());
}

#[test]
fn provider_flag_reads_both_spellings() {
    assert_eq!(
        provider_flag(&args(&["--provider", "anthropic"])),
        Some("anthropic")
    );
    assert_eq!(
        provider_flag(&args(&["--provider=freellm"])),
        Some("freellm")
    );
    assert_eq!(provider_flag(&args(&["-m", "x"])), None);
}
