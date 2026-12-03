use super::decide as decide_with;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const ART_TABLE: &[(&str, &str)] = &[
    ("format.bloquant", "fix"),
    ("format.majeur", "fix"),
    ("criterion.bloquant", "ask"),
    ("criterion.majeur", "ask"),
    ("animation.bloquant", "ask"),
    ("animation.majeur", "ask"),
    ("drawing.bloquant", "ask"),
    ("drawing.majeur", "accept"),
    ("format.mineur", "accept"),
    ("criterion.mineur", "accept"),
    ("animation.mineur", "accept"),
    ("drawing.mineur", "accept"),
    ("spec.bloquant", "fix"),
    ("spec.majeur", "ask"),
    ("spec.mineur", "accept"),
];

fn art_table() -> BTreeMap<String, String> {
    ART_TABLE
        .iter()
        .map(|(cell, action)| (cell.to_string(), action.to_string()))
        .collect()
}

fn decide(with: &BTreeMap<String, Value>) -> BTreeMap<String, Value> {
    decide_with(with, &art_table())
}

fn with_findings(findings: Value) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("findings".to_string(), findings),
        ("review".to_string(), json!("need-fix")),
    ])
}

fn finding(id: &str, category: &str, severity: &str) -> Value {
    json!({ "id": id, "category": category, "severity": severity })
}

fn output(outputs: &BTreeMap<String, Value>, key: &str) -> String {
    outputs[key].as_str().unwrap().to_string()
}

#[test]
fn every_cell_of_the_table_gives_its_action() {
    for (cell, expected) in ART_TABLE {
        let (category, severity) = cell.split_once('.').unwrap();
        let outputs = decide(&with_findings(json!([finding("A1", category, severity)])));
        assert_eq!(output(&outputs, "action"), *expected, "{cell}");
        let ids = if *expected == "fix" { "A1" } else { "" };
        assert_eq!(output(&outputs, "fix_ids"), ids, "{cell}");
    }
}

#[test]
fn the_most_cautious_action_wins_and_fix_ids_list_the_fix_findings() {
    let findings = json!([
        finding("A1", "format", "bloquant"),
        finding("A2", "drawing", "majeur"),
        finding("A3", "format", "majeur"),
    ]);
    let outputs = decide(&with_findings(findings.clone()));
    assert_eq!(output(&outputs, "action"), "fix");
    assert_eq!(output(&outputs, "fix_ids"), "A1,A3");
    assert_eq!(output(&outputs, "review"), "need-fix");

    let mut asking = findings.as_array().unwrap().clone();
    asking.push(finding("A4", "criterion", "majeur"));
    let outputs = decide(&with_findings(json!(asking)));
    assert_eq!(output(&outputs, "action"), "ask");
}

#[test]
fn accepted_findings_let_the_review_through() {
    let outputs = decide(&with_findings(json!([finding("A1", "drawing", "majeur")])));
    assert_eq!(output(&outputs, "action"), "accept");
    assert_eq!(output(&outputs, "review"), "done");
}

#[test]
fn unknown_or_missing_category_or_severity_asks() {
    for item in [
        finding("A1", "color", "bloquant"),
        finding("A1", "format", "critique"),
        json!({ "id": "A1", "severity": "mineur" }),
        json!({ "id": "A1", "category": "format" }),
    ] {
        let outputs = decide(&with_findings(json!([item])));
        assert_eq!(output(&outputs, "action"), "ask");
    }
}

#[test]
fn a_finding_without_category_takes_the_default_category() {
    let mut with = with_findings(json!([{ "id": "S1", "severity": "bloquant" }]));
    with.insert("category".to_string(), json!("spec"));
    let outputs = decide(&with);
    assert_eq!(output(&outputs, "action"), "fix");
    assert_eq!(output(&outputs, "fix_ids"), "S1");
}

#[test]
fn an_empty_list_is_accepted_and_keeps_the_verdict() {
    let outputs = decide(&with_findings(json!([])));
    assert_eq!(output(&outputs, "action"), "accept");
    assert_eq!(output(&outputs, "review"), "need-fix");
}

#[test]
fn a_findings_file_is_read_and_a_missing_one_asks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("findings.json");
    std::fs::write(
        &path,
        json!({ "findings": [finding("A1", "format", "majeur")] }).to_string(),
    )
    .unwrap();
    let outputs = decide(&with_findings(json!(path.to_string_lossy())));
    assert_eq!(output(&outputs, "action"), "fix");
    assert_eq!(output(&outputs, "fix_ids"), "A1");

    let missing = dir.path().join("absent.json");
    let outputs = decide(&with_findings(json!(missing.to_string_lossy())));
    assert_eq!(output(&outputs, "action"), "ask");
    assert_eq!(output(&outputs, "review"), "need-fix");
}

#[test]
fn no_policy_table_asks_for_every_finding() {
    let with = with_findings(json!([finding("A1", "drawing", "mineur")]));
    let outputs = decide_with(&with, &BTreeMap::new());
    assert_eq!(output(&outputs, "action"), "ask");
    assert_eq!(output(&outputs, "review"), "need-fix");
}

#[test]
fn a_failed_policy_read_gives_an_empty_table() {
    assert!(super::table_of(aidp_flows::ActionOutcome::TechnicalError("x".into())).is_empty());
    assert!(super::table_of(aidp_flows::ActionOutcome::Ok(BTreeMap::new())).is_empty());
    let cells = BTreeMap::from([("decisions".to_string(), json!({ "spec.mineur": "accept" }))]);
    let table = super::table_of(aidp_flows::ActionOutcome::Ok(cells));
    assert_eq!(table["spec.mineur"], "accept");
}
