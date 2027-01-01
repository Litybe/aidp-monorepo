use super::*;
use serde_json::json;

#[test]
fn a_report_without_a_snapshot_keeps_its_nulls() {
    let report = PixellabBalanceReport {
        balance: None,
        below_reserve: false,
        min_reserve: 0.0,
        raw: None,
        recorded_at: None,
        run_id: None,
    };
    assert_eq!(
        serde_json::to_string(&json!(report)).unwrap(),
        r#"{"balance":null,"belowReserve":false,"minReserve":0.0,"raw":null,"recordedAt":null,"runId":null}"#
    );
}

#[test]
fn a_report_of_a_snapshot_keeps_its_wire_text() {
    let report = PixellabBalanceReport {
        balance: Some(6.0),
        below_reserve: true,
        min_reserve: 10.0,
        raw: Some(json!({ "credits": 6 })),
        recorded_at: Some("2026-11-06T10:00:00Z".to_string()),
        run_id: Some("run-1".to_string()),
    };
    assert_eq!(
        serde_json::to_string(&json!(report)).unwrap(),
        r#"{"balance":6.0,"belowReserve":true,"minReserve":10.0,"raw":{"credits":6},"recordedAt":"2026-11-06T10:00:00Z","runId":"run-1"}"#
    );
}
