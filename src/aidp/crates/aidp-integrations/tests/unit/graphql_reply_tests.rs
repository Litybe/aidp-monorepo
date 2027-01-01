use super::*;

#[test]
fn the_errors_of_any_page_fail_the_reply() {
    let pages = r#"[{"data":{}},{"data":{},"errors":[{"message":"one"},{"message":"two"}]}]"#;
    assert_eq!(
        graphql_reply(pages).unwrap_err().to_string(),
        "GitHub refused the request: one; two"
    );
    assert!(graphql_reply(r#"{"data":{},"errors":[]}"#).is_ok());
}
