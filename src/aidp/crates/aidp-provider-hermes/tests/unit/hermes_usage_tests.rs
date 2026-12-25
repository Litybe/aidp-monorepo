use super::{parse_usage, provider_flag};

const ANTHROPIC: &str = include_str!("../fixtures/usage/anthropic.json");
const ANTIGRAVITY: &str = include_str!("../fixtures/usage/antigravity.json");
const JUST_RESET: &str = include_str!("../fixtures/usage/anthropic_just_reset.json");
const FETCHED_AT_SECS: i64 = 1_798_218_610;

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn anthropic_windows_feed_the_subscription() {
    let report = parse_usage(ANTHROPIC).expect("report");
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
    let report = parse_usage(JUST_RESET).expect("report");
    let subscription = report.subscription.expect("subscription");
    let five_hour = subscription.five_hour.expect("five hour");
    assert_eq!(five_hour.utilization, 0.0);
    assert_eq!(five_hour.resets_at, FETCHED_AT_SECS + 5 * 3600);
    let seven_day = subscription.seven_day.expect("seven day");
    assert_eq!(seven_day.resets_at, FETCHED_AT_SECS + 7 * 86_400);
}

#[test]
fn other_providers_have_no_subscription() {
    let report = parse_usage(ANTIGRAVITY).expect("report");
    assert!(report.subscription.is_none());
    assert_eq!(report.groups[0].windows.len(), 2);
}

#[test]
fn empty_output_is_no_report_and_garbage_is_an_error() {
    assert!(parse_usage("  \n").is_none());
    assert!(parse_usage("boom").expect("report").error.is_some());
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
