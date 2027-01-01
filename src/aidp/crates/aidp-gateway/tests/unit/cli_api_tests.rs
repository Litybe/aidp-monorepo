use super::*;

#[test]
fn parse_inputs_trims_keys_and_values() {
    let map = parse_inputs(vec![" track = deep ".to_string()]).unwrap();
    assert_eq!(map["track"], json!("deep"));
}

#[test]
fn parse_inputs_rejects_a_pair_without_equals() {
    let error = parse_inputs(vec!["track".to_string()]).unwrap_err();
    assert!(error.to_string().contains("key=value"));
}

#[test]
fn start_requires_a_template_or_a_prompt() {
    let params = StartParams {
        project: "p".to_string(),
        ..StartParams::default()
    };
    let error = start(&None, params).unwrap_err();
    assert!(error.to_string().contains("--template"));
}

#[test]
fn raw_reply_renders_strings_without_quotes() {
    assert_eq!(Reply::raw(json!("ok")).text(), "ok");
}

#[test]
fn started_session_reply_names_the_session() {
    let reply = Reply::new(
        json!({ "id": "s1", "templateId": "dev", "projectName": "proj" }),
        TextView::StartedSession,
    );
    assert_eq!(reply.text(), "session s1 started (dev on proj)");
}

#[test]
fn automations_add_reports_a_refused_update_instead_of_posting_it_again() {
    let workspace = aidp_testkit::TempWorkspace::new("automations-add-refused");
    std::fs::create_dir_all(workspace.path()).unwrap();
    let file = workspace.path().join("automation.json");
    std::fs::write(&file, r#"{"id":"a1","name":"n"}"#).unwrap();
    let (url, server) = aidp_testkit::fake_http::serve_once(
        aidp_testkit::fake_http::json_response("400 Bad Request", r#"{"error":"invalid trigger"}"#),
    );
    let error = automations_add(&Some(url), &file).unwrap_err();
    assert_eq!(error.to_string(), "HTTP 400: invalid trigger");
    assert!(server.join().unwrap().text().starts_with("PUT "));
}
