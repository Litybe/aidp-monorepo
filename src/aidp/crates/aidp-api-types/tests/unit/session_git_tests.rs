use super::*;
use crate::models::enums::ci_verdict::CiVerdict;
use crate::models::enums::session_pr_state::SessionPrState;

#[test]
fn the_checks_of_a_session_ci_stay_flat_on_the_wire() {
    let ci = SessionCi {
        checks: SessionPrChecks {
            verdict: CiVerdict::Failed,
            failed: vec!["lint".to_string()],
            pending: 1,
        },
        url: None,
    };
    let wire = r#"{"verdict":"failed","failed":["lint"],"pending":1,"url":null}"#;
    assert_eq!(serde_json::to_string(&ci).unwrap(), wire);
    assert_eq!(serde_json::from_str::<SessionCi>(wire).unwrap(), ci);
}

#[test]
fn an_unknown_verdict_or_state_reads_as_unknown() {
    let verdict: CiVerdict = serde_json::from_str(r#""stale""#).unwrap();
    let state: SessionPrState = serde_json::from_str(r#""draft""#).unwrap();
    assert_eq!(
        (verdict, state),
        (CiVerdict::Unknown, SessionPrState::Unknown)
    );
}
