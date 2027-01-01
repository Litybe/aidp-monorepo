use super::*;

#[test]
fn a_cost_report_becomes_the_c7_footer() {
    let cost = aidp_gateway_sessions::ticket_cost::ticket_cost("GH-7", &[], &[], None, None);
    let report = serde_json::to_value(&cost).unwrap();
    let footer = footer_of(report).expect("footer");
    assert_eq!(footer, ticket_footer(&cost));
    assert!(footer.starts_with("Coût : "), "{footer}");
}

#[test]
fn a_malformed_report_gives_no_footer() {
    assert_eq!(footer_of(serde_json::json!({ "nope": 1 })), None);
}
