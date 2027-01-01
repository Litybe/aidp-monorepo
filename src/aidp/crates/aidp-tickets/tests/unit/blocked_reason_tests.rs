use super::*;

#[test]
fn every_blocked_reason_keeps_its_stored_spelling_and_free_text_is_not_one() {
    for (text, reason) in [
        ("needs-refine", BlockedReason::NeedsRefine),
        ("needs-routing", BlockedReason::NeedsRouting),
        ("skip", BlockedReason::Skip),
        ("not-ready", BlockedReason::NotReady),
        ("pr-closed", BlockedReason::PrClosed),
        ("gate:review", BlockedReason::Gate("review".to_string())),
        ("label:bug", BlockedReason::Label("bug".to_string())),
    ] {
        assert_eq!(BlockedReason::parse(text), Some(reason.clone()));
        assert_eq!(reason.to_string(), text);
        assert!(reason.is(Some(text)));
    }
    assert_eq!(BlockedReason::parse("waiting for the vendor"), None);
    assert!(!BlockedReason::Skip.is(None));
}
