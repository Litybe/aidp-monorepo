use super::*;
use crate::models::restore_outcome::RestoreOutcome;

#[test]
fn a_blocked_checkout_prints_the_same_document() {
    let outcome = CheckoutOutcome {
        base: "master",
        blocked: true,
        blocked_reason: Some(CheckoutReason::Dirty),
        branch: "feature/x",
        created: false,
        files: Some(vec!["a.rs".to_string()]),
        message: Some("m".to_string()),
    };
    assert_eq!(
        serde_json::to_string(&outcome).unwrap(),
        r#"{"base":"master","blocked":true,"blocked_reason":"dirty-checkout","branch":"feature/x","created":false,"files":["a.rs"],"message":"m"}"#
    );
}

#[test]
fn a_restore_prints_only_the_keys_it_has() {
    let outcome = RestoreOutcome {
        base: "master",
        pulled: Some(true),
        reason: Some(CheckoutReason::AlreadyOnBase),
        ..RestoreOutcome::default()
    };
    assert_eq!(
        serde_json::to_string(&outcome).unwrap(),
        r#"{"base":"master","pulled":true,"reason":"already-on-base","restored":false}"#
    );
}
