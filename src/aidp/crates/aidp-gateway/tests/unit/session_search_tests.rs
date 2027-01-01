use super::*;
use aidp_gateway_base::models::session_record::SessionRecord;
use serde_json::json;

fn sample_projects() -> Vec<Project> {
    vec![serde_json::from_value(json!({
        "id": "p1",
        "name": "PixelHood",
        "path": "D:/Projects/PixelHood",
    }))
    .unwrap()]
}

fn sample_record(id: &str, title: &str, status: &str) -> SessionRecord {
    serde_json::from_value(json!({
        "id": id,
        "projectId": "p1",
        "projectName": "PixelHood",
        "cwd": "D:/Projects/PixelHood",
        "engine": "prompt",
        "permissionMode": "default",
        "status": status,
        "startedAt": "2026-12-13T10:00:00Z",
        "origin": { "kind": "studio-chat" },
        "title": title,
    }))
    .unwrap()
}

fn sample_sessions() -> Vec<UnifiedSession> {
    vec![
        UnifiedSession {
            id: "s1".to_string(),
            provider: "claude".to_string(),
            origin: "studio-chat".to_string(),
            cwd: "D:/Projects/PixelHood".to_string(),
            git_branch: None,
            first_prompt: "Fix wall jump".to_string(),
            started: Some("2026-12-13T10:00:00Z".to_string()),
            modified: "2026-12-13T10:30:00Z".to_string(),
            entrypoint: "studio-chat".to_string(),
            cost_usd: None,
            model: Some("claude-sonnet-4-5".to_string()),
            daemon_id: Some("d1".to_string()),
            session: Some(sample_record("d1", "#412 Saut mural", "running")),
        },
        UnifiedSession {
            id: "s2".to_string(),
            provider: "hermes".to_string(),
            origin: "external".to_string(),
            cwd: "D:/Other".to_string(),
            git_branch: None,
            first_prompt: "Physics notes".to_string(),
            started: Some("2026-11-01T10:00:00Z".to_string()),
            modified: "2026-11-01T10:30:00Z".to_string(),
            entrypoint: "external".to_string(),
            cost_usd: None,
            model: None,
            daemon_id: None,
            session: None,
        },
    ]
}

#[test]
fn search_groups_hits_by_session_and_computes_facets() {
    let now = DateTime::parse_from_rfc3339("2026-12-13T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let sessions = sample_sessions();
    let projects = sample_projects();
    let resp = execute_search(
        &sessions,
        &projects,
        SearchParams {
            query: "coyote time".to_string(),
            ..SearchParams::default()
        },
        now,
        |session| match session.id.as_str() {
            "s1" => vec![
                json!({ "kind": "user_message", "text": "Ajuster le coyote time a 0.1s", "ts": 1700000000000_i64 }),
                json!({ "kind": "tool_result", "content": "WallJumpTests coyote time failed", "ts": 1700000005000_i64 }),
            ],
            "s2" => vec![
                json!({ "kind": "text", "text": "Le coyote time se mesure en secondes.", "ts": 1700000010000_i64 }),
            ],
            _ => Vec::new(),
        },
    );
    assert_eq!(resp.total_sessions, 2);
    assert_eq!(resp.total_hits, 3);
    assert_eq!(resp.groups[0].title, "#412 Saut mural");
    assert_eq!(resp.groups[0].project_name.as_deref(), Some("PixelHood"));
    assert_eq!(resp.groups[0].hits.len(), 2);
    assert_eq!(resp.facets.providers.len(), 2);
}

#[test]
fn search_respects_provider_days_role_and_pagination() {
    let now = DateTime::parse_from_rfc3339("2026-12-13T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let sessions = sample_sessions();
    let projects = sample_projects();
    let resp = execute_search(
        &sessions,
        &projects,
        SearchParams {
            query: "coyote".to_string(),
            providers: vec!["claude".to_string()],
            days: Some(7),
            roles: vec![SessionSearchRole::Tool],
            limit: 1,
            offset: 0,
            ..SearchParams::default()
        },
        now,
        |session| match session.id.as_str() {
            "s1" => vec![
                json!({ "kind": "user_message", "text": "coyote user" }),
                json!({ "kind": "tool_result", "content": "coyote tool" }),
            ],
            _ => Vec::new(),
        },
    );
    assert_eq!(resp.total_sessions, 1);
    assert_eq!(resp.total_hits, 1);
    assert_eq!(resp.groups[0].hits[0].role, SessionSearchRole::Tool);
    assert!(resp.next_offset.is_none());
}

#[test]
fn an_answer_to_a_question_is_searchable_as_the_user() {
    let event = json!({ "kind": "user_reply", "answers": { "Which way?": "left" }, "ts": 5 });

    assert_eq!(
        extract_event_entry(&event),
        Some((
            SessionSearchRole::User,
            r#"{"Which way?":"left"}"#.to_string(),
            Some(5)
        ))
    );
}

#[test]
fn a_days_bound_older_than_the_calendar_keeps_every_session() {
    let now = chrono::Utc::now();

    assert!(within_days("2020-01-01T00:00:00Z", Some(u32::MAX), now));
}

#[test]
fn a_blank_title_names_the_session_by_its_prompt_then_its_target() {
    let mut record = sample_record("s1", "   ", "done");
    record.target = Some("#42".to_string());
    assert_eq!(record.display_title(Some("fix it")), Some("fix it"));
    assert_eq!(record.display_title(Some(" ")), Some("#42"));
    assert_eq!(record.display_title(None), Some("#42"));
    record.target = None;
    record.template_id = None;
    assert_eq!(record.display_title(None), None);
}
