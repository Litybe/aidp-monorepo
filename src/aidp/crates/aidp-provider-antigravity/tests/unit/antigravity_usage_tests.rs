use super::parse_usage;

const FIXTURE: &str = include_str!("../fixtures/antigravity/usage.json");

#[test]
fn usage_fixture_maps_groups_and_windows() {
    let report = parse_usage(FIXTURE);
    assert_eq!(report.error, None);
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].name, "Gemini Models");
    let five_hour = &report.groups[0].windows[1];
    assert_eq!(five_hour.id, "gemini-5h");
    assert_eq!(five_hour.label, "Five Hour Limit Remaining");
    assert_eq!(five_hour.window, "5h");
    assert_eq!(five_hour.reset_at.as_deref(), Some("2026-12-02T22:35:51Z"));
}

#[test]
fn epoch_reset_time_is_null() {
    let report = parse_usage(FIXTURE);
    assert!(report.groups[1]
        .windows
        .iter()
        .all(|w| w.reset_at.is_none()));
    assert_eq!(report.groups[1].windows[0].remaining_fraction, 1.0);
}

#[test]
fn sign_in_message_is_an_error() {
    let report = parse_usage("Please sign in\nrun agy login");
    assert_eq!(report.error.as_deref(), Some("Please sign in"));
    assert!(report.groups.is_empty());
}
