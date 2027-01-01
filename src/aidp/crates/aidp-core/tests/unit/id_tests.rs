use super::*;
use crate::clock::FixedClock;

#[test]
fn fixed_id_gen_ignores_the_clock_and_always_returns_the_same_id() {
    let gen = FixedIdGen("FIXED-0001".to_string());
    let clock = FixedClock::from_rfc3339("2026-01-01T00:00:00Z");
    assert_eq!(gen.new_run_id(&clock), "FIXED-0001");
    assert_eq!(gen.new_run_id(&clock), "FIXED-0001");
}

#[test]
fn system_id_gen_embeds_the_clock_timestamp() {
    let gen = SystemIdGen;
    let clock = FixedClock::from_rfc3339("2026-01-01T00:00:00Z");
    let id = gen.new_run_id(&clock);
    assert!(id.starts_with("20260101-000000-"));
    assert_eq!(id.len(), "20260101-000000-".len() + 4);
}

#[test]
fn the_suffix_comes_from_the_clock() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00.000006789Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    let clock = FixedClock(now);
    let id = SystemIdGen.new_run_id(&clock);
    assert_eq!(id, "20260101-000000-1a85");
    assert!(is_run_id(&id));
}
