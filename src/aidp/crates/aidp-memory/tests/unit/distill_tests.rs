use super::*;
use crate::models::constants::limits::{TEXT_MAX_CHARS, TITLE_MAX_CHARS};
use crate::models::enums::{memory_kind::MemoryKind, route::Route};
use serde_json::json;

const SESSION: &str = "abcdef12";
const REPLY: &str = "Voici :\n```json\n{\"proposals\":[{\"kind\":\"decision\",\"title\":\"T\",\"text\":\"X\"}]}\n```";

#[test]
fn a_turn_needs_several_new_prompts() {
    assert!(!should_distill(DistillTrigger::Turn, 4, 0));
    assert!(should_distill(DistillTrigger::Turn, 5, 0));
    assert!(!should_distill(DistillTrigger::Turn, 9, 5));
    assert!(should_distill(DistillTrigger::Turn, 10, 5));
}

#[test]
fn a_boundary_needs_one_new_prompt_and_a_real_session() {
    assert!(should_distill(DistillTrigger::Boundary, 2, 0));
    assert!(!should_distill(DistillTrigger::Boundary, 1, 0));
    assert!(!should_distill(DistillTrigger::Boundary, 6, 6));
    assert!(should_distill(DistillTrigger::Boundary, 7, 6));
}

#[test]
fn the_reply_is_extracted_and_tied_to_the_session() {
    let document: Value =
        serde_json::from_str(&proposals_from_reply(REPLY, SESSION).unwrap()).unwrap();
    assert_eq!(document["proposals"][0]["refs"][0]["type"], "session");
    assert_eq!(document["proposals"][0]["refs"][0]["id"], SESSION);
    assert_eq!(
        document["proposals"][0]["refs"].to_string(),
        r#"[{"id":"abcdef12","type":"session"}]"#
    );
}

#[test]
fn the_reply_is_capped() {
    let items = vec![json!({"kind":"fact","title":"T","text":"X"}); 8];
    let reply = json!({ "proposals": items }).to_string();
    let document: Value =
        serde_json::from_str(&proposals_from_reply(&reply, SESSION).unwrap()).unwrap();
    assert_eq!(
        document["proposals"].as_array().unwrap().len(),
        MAX_PROPOSALS_PER_FILE
    );
}

#[test]
fn a_reply_without_json_is_invalid() {
    for reply in ["aucune", "} puis {", "{\"autre\":1}"] {
        assert!(matches!(
            proposals_from_reply(reply, SESSION),
            Err(MemoryError::Invalid(_))
        ));
    }
}

#[test]
fn a_fenced_snippet_inside_a_proposal_does_not_hide_the_reply() {
    let reply =
        r#"voici {"proposals":[{"kind":"fact","title":"T","text":"wrap it as ```json {} ```"}]}"#;
    let document: Value =
        serde_json::from_str(&proposals_from_reply(reply, SESSION).unwrap()).unwrap();
    assert_eq!(document["proposals"].as_array().unwrap().len(), 1);
}

#[test]
fn a_windows_path_in_the_reply_is_read() {
    let reply = r#"voici {"proposals":[{"kind":"fact","title":"T","text":"C:\Users\a"}]}"#;
    let document: Value =
        serde_json::from_str(&proposals_from_reply(reply, SESSION).unwrap()).unwrap();
    assert_eq!(document["proposals"][0]["text"], r"C:\Users\a");
}

#[test]
fn the_instructions_name_every_kind_route_and_limit() {
    let prompt = distill_prompt("");
    for expected in [
        MemoryKind::LABELS.join("|"),
        Route::LABELS.join("|"),
        format!("{TITLE_MAX_CHARS} caracteres max"),
        format!("{TEXT_MAX_CHARS} caracteres max"),
        format!("{MAX_PROPOSALS_PER_FILE} au plus"),
    ] {
        assert!(prompt.contains(&expected), "{expected}");
    }
}
