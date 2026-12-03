use serde_json::json;

use super::map_free_usage;

#[test]
fn free_usage_maps_month_totals_and_unlimited_caps() {
    let usage = map_free_usage(&json!({
        "object": "usage", "month": "2026-12", "resetsAt": "2027-01-01T00:00:00.000Z",
        "requests": 14, "tokens": 56697,
        "byKey": [
            {"requests": 4, "tokens": 10, "requestCap": null, "tokenCap": null},
            {"requests": 10, "tokens": 20, "requestCap": 100, "tokenCap": null}
        ]
    }))
    .expect("usage");
    assert_eq!(usage.period, "2026-12");
    assert_eq!(usage.requests, 14);
    assert_eq!(usage.tokens, 56697);
    assert_eq!(usage.reset_at.as_deref(), Some("2027-01-01T00:00:00.000Z"));
    assert_eq!(usage.request_cap, None);
    assert_eq!(usage.token_cap, None);
}

#[test]
fn free_usage_sums_caps_when_every_key_has_one() {
    let usage = map_free_usage(&json!({
        "month": "2026-12", "requests": 1, "tokens": 2,
        "byKey": [{"requestCap": 100, "tokenCap": 5}, {"requestCap": 50, "tokenCap": 7}]
    }))
    .expect("usage");
    assert_eq!(usage.request_cap, Some(150));
    assert_eq!(usage.token_cap, Some(12));
}

#[test]
fn body_without_month_is_not_usage() {
    assert_eq!(map_free_usage(&json!({"error": "not found"})), None);
}
