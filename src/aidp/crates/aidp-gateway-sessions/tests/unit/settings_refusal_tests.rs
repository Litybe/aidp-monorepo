use super::*;

#[test]
fn a_refusal_lists_each_issue_by_key() {
    let refusal = SettingsRefusal {
        code: "c",
        error: "e",
        issues: vec![SettingsIssue {
            key: "daemon.port".to_string(),
            message: "m".to_string(),
        }],
    };
    assert_eq!(
        serde_json::to_string(&refusal).unwrap(),
        r#"{"code":"c","error":"e","issues":[{"key":"daemon.port","message":"m"}]}"#
    );
}
