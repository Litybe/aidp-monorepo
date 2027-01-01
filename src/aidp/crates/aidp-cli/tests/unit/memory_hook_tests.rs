use super::deadline_passed;
use aidp_memory::models::enums::distill_trigger::DistillTrigger;
use std::time::Duration;

#[test]
fn the_deadline_is_reached_exactly_at_its_value() {
    let deadline = Duration::from_secs(8);
    assert!(!deadline_passed(Duration::from_millis(7999), deadline));
    assert!(deadline_passed(deadline, deadline));
    assert!(deadline_passed(Duration::from_secs(9), deadline));
}

#[test]
fn the_deadline_never_exceeds_the_hard_cap() {
    let cap = crate::models::constants::memory_hook::HOOK_DEADLINE_CAP;
    assert!(deadline_passed(cap, Duration::MAX));
    assert!(!deadline_passed(
        cap - Duration::from_millis(1),
        Duration::MAX
    ));
}

#[test]
fn a_typographic_apostrophe_stays_inside_the_powershell_literal() {
    let script = super::distill_script("aidp.exe", "s1", "n.md", "C:\\L\u{2019}\u{e9}quipe");
    assert_eq!(
        script,
        "Start-Process -WindowStyle Hidden -FilePath 'aidp.exe' -ArgumentList \
         'memory distill --session \"s1\" --journal \"n.md\" --project \"C:\\L\u{2019}\u{2019}\u{e9}quipe\"'"
    );
}

#[test]
fn a_trailing_backslash_does_not_escape_the_closing_quote() {
    assert_eq!(super::windows_argument("C:\\"), "\"C:\\\\\"");
    assert_eq!(super::windows_argument("C:\\game"), "\"C:\\game\"");
    assert_eq!(super::windows_argument("a\\\"b"), "\"a\\\\\\\"b\"");
}

#[test]
fn a_failed_launch_is_not_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let ledger = dir.path().join("distilled.json");
    let trigger = DistillTrigger::Boundary;

    let failed = super::claim_distill(&ledger, "s1", 100, trigger, || anyhow::bail!("refused"));

    assert!(failed.is_err());
    assert!(!ledger.exists());
    super::claim_distill(&ledger, "s1", 100, trigger, || Ok(())).unwrap();
    assert_eq!(std::fs::read_to_string(&ledger).unwrap(), r#"{"s1":100}"#);
}

#[test]
fn an_unreadable_ledger_is_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let ledger = dir.path().join("distilled.json");
    std::fs::write(&ledger, "{not json").unwrap();

    let result = super::claim_distill(&ledger, "s1", 100, DistillTrigger::Boundary, || {
        panic!("nothing is launched over an unreadable ledger")
    });

    assert!(result.is_err());
    assert_eq!(std::fs::read_to_string(&ledger).unwrap(), "{not json");
}
