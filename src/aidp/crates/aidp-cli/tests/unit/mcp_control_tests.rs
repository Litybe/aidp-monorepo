use super::*;
use crate::commands::mcp::stdio::LineHandler;
use std::sync::Mutex;

struct FakeBackend {
    answers: Vec<(&'static str, Result<Value, HttpFailure>)>,
    seen: Mutex<Vec<ControlRequest>>,
}

impl ControlBackend for FakeBackend {
    fn call(&self, request: &ControlRequest) -> Result<Value, HttpFailure> {
        self.seen.lock().unwrap().push(request.clone());
        self.answers
            .iter()
            .find(|(path, _)| *path == request.path)
            .map(|(_, answer)| answer.clone())
            .unwrap_or_else(|| Ok(json!({})))
    }
}

fn fake(answers: Vec<(&'static str, Result<Value, HttpFailure>)>) -> FakeBackend {
    FakeBackend {
        answers,
        seen: Mutex::new(Vec::new()),
    }
}

fn call(backend: &FakeBackend, name: &str, arguments: Value) -> Value {
    let line = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    });
    let server = McpControlServer { backend };
    serde_json::from_str(&server.handle_line(&line.to_string()).unwrap()).unwrap()
}

fn text(reply: &Value) -> String {
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn tools_list_has_every_tool_with_an_object_schema() {
    let backend = fake(vec![]);
    let server = McpControlServer { backend: &backend };
    let reply: Value = serde_json::from_str(
        &server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .unwrap(),
    )
    .unwrap();
    let tools = reply["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "aidp_health",
            "aidp_update_status",
            "aidp_update_apply",
            "aidp_sessions_list",
            "aidp_session_get",
            "aidp_session_start",
            "aidp_session_send",
            "aidp_runs_list",
            "aidp_run_get",
            "aidp_tickets_list",
            "aidp_flows_list",
            "aidp_diagnostics",
            "unity_health",
            "unity_asset_deps",
            "unity_sprites",
            "unity_audio",
            "unity_prefabs",
            "unity_prefab_inspect",
            "unity_prefab_patch",
            "unity_anims",
            "unity_anim_inspect",
            "unity_animators",
            "unity_animator_inspect",
            "unity_scriptables",
            "unity_scriptable_table",
            "unity_scriptable_patch",
            "unity_scenes",
            "unity_palette",
            "unity_build",
            "unity_profiler_record",
        ]
    );
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(!tool["description"].as_str().unwrap().is_empty());
    }
}

#[test]
fn initialize_names_the_control_server() {
    let backend = fake(vec![]);
    let server = McpControlServer { backend: &backend };
    let reply: Value = serde_json::from_str(
        &server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(reply["result"]["serverInfo"]["name"], "aidp-control");
}

#[test]
fn simple_tools_hit_their_route() {
    let backend = fake(vec![]);
    for (tool, path) in [
        ("aidp_health", "/api/health"),
        ("aidp_update_status", "/api/update"),
        ("aidp_diagnostics", "/api/diagnostics"),
        ("aidp_runs_list", "/api/runs"),
        ("aidp_flows_list", "/api/flows"),
        ("aidp_run_get", "/api/runs/r-1"),
    ] {
        let reply = call(&backend, tool, json!({ "id": "r-1" }));
        assert_eq!(reply["result"]["isError"], false, "{tool}");
        let seen = backend.seen.lock().unwrap().pop().unwrap();
        assert_eq!(
            (seen.method.as_str(), seen.path.as_str()),
            ("GET", path),
            "{tool}"
        );
    }
}

#[test]
fn update_apply_posts_when_and_rejects_other_values() {
    let backend = fake(vec![]);
    call(&backend, "aidp_update_apply", json!({ "when": "idle" }));
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(seen.method, ControlMethod::Post);
    assert_eq!(seen.path, "/api/update/apply");
    assert_eq!(seen.body, Some(json!({ "when": "idle" })));
    let bad = call(&backend, "aidp_update_apply", json!({ "when": "soon" }));
    assert_eq!(bad["result"]["isError"], true);
    assert!(backend.seen.lock().unwrap().is_empty());
}

#[test]
fn sessions_list_passes_limit_and_status_and_caps_the_list() {
    let many: Vec<Value> = (0..50).map(|index| json!({ "id": index })).collect();
    let backend = fake(vec![("/api/sessions", Ok(Value::Array(many)))]);
    let reply = call(
        &backend,
        "aidp_sessions_list",
        json!({ "limit": 3, "status": "done" }),
    );
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        seen.query,
        vec![("limit", "3".to_string()), ("status", "done".to_string())]
    );
    let list: Value = serde_json::from_str(&text(&reply)).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
}

#[test]
fn tickets_list_maps_state_to_status_and_caps_entries() {
    let entries: Vec<Value> = (0..30).map(|index| json!({ "key": index })).collect();
    let backend = fake(vec![("/api/tickets", Ok(json!({ "entries": entries })))]);
    let reply = call(
        &backend,
        "aidp_tickets_list",
        json!({ "state": "ready", "limit": 5 }),
    );
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert!(seen.query.contains(&("status", "ready".to_string())));
    let list: Value = serde_json::from_str(&text(&reply)).unwrap();
    assert_eq!(list["entries"].as_array().unwrap().len(), 5);
}

#[test]
fn session_get_returns_the_record_and_the_event_tail() {
    let events: Vec<Value> = (0..50).map(|index| json!({ "n": index })).collect();
    let backend = fake(vec![
        ("/api/sessions/s-1", Ok(json!({ "id": "s-1" }))),
        ("/api/sessions/s-1/events", Ok(Value::Array(events))),
    ]);
    let reply = call(&backend, "aidp_session_get", json!({ "id": "s-1" }));
    let value: Value = serde_json::from_str(&text(&reply)).unwrap();
    assert_eq!(value["session"]["id"], "s-1");
    assert_eq!(value["eventsTotal"], 50);
    let tail = value["events"].as_array().unwrap();
    assert_eq!(tail.len(), EVENTS_TAIL);
    assert_eq!(tail[EVENTS_TAIL - 1]["n"], 49);
}

#[test]
fn session_start_resolves_the_project_by_checkout_path() {
    let backend = fake(vec![(
        "/api/projects",
        Ok(json!([{ "id": "p-1", "name": "demo", "path": "W:/demo" }])),
    )]);
    call(
        &backend,
        "aidp_session_start",
        json!({ "cwd": "w:\\demo\\", "prompt": "hello", "model": "claude-sonnet-5" }),
    );
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/api/sessions")
    );
    assert_eq!(
        seen.body,
        Some(json!({
            "projectId": "p-1", "engine": "prompt", "prompt": "hello", "model": "claude-sonnet-5",
        }))
    );
    let unknown = call(
        &backend,
        "aidp_session_start",
        json!({ "cwd": "W:/other", "prompt": "x" }),
    );
    assert_eq!(unknown["result"]["isError"], true);
}

#[test]
fn session_send_posts_the_reply_text() {
    let backend = fake(vec![]);
    call(
        &backend,
        "aidp_session_send",
        json!({ "id": "s-1", "prompt": "go on" }),
    );
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(seen.path, "/api/sessions/s-1/reply");
    assert_eq!(seen.body, Some(json!({ "text": "go on" })));
}

#[test]
fn path_injection_in_an_id_is_refused() {
    let backend = fake(vec![]);
    for id in ["../sessions", ".", "..", "a..b"] {
        let reply = call(&backend, "aidp_run_get", json!({ "id": id }));
        assert_eq!(reply["result"]["isError"], true, "{id}");
    }
    assert!(backend.seen.lock().unwrap().is_empty());
}

#[test]
fn http_error_becomes_an_error_result_with_status_and_message() {
    let backend = fake(vec![(
        "/api/update/apply",
        Err(HttpFailure {
            status: Some(409),
            message: "no verified package".to_string(),
        }),
    )]);
    let reply = call(&backend, "aidp_update_apply", json!({ "when": "now" }));
    assert_eq!(reply["result"]["isError"], true);
    assert_eq!(text(&reply), "HTTP 409: no verified package");
}

#[test]
fn long_answers_are_truncated_with_a_marker() {
    let big = "x".repeat(MAX_TEXT_CHARS * 2);
    let backend = fake(vec![("/api/diagnostics", Ok(json!({ "blob": big })))]);
    let reply = call(&backend, "aidp_diagnostics", json!({}));
    let out = text(&reply);
    assert!(out.chars().count() < MAX_TEXT_CHARS + 100);
    assert!(out.contains("[truncated, "));
}

#[test]
fn unknown_tool_is_a_protocol_error() {
    let backend = fake(vec![]);
    let reply = call(&backend, "aidp_delete_everything", json!({}));
    assert_eq!(reply["error"]["code"], -32602);
}

#[test]
fn unity_prefab_and_anim_tools_hit_their_routes() {
    let backend = fake(vec![]);
    for (tool, path) in [
        ("unity_prefabs", "/api/unity/prefabs"),
        ("unity_prefab_inspect", "/api/unity/prefab"),
        ("unity_anims", "/api/unity/anims"),
        ("unity_anim_inspect", "/api/unity/anim"),
        ("unity_animators", "/api/unity/animators"),
        ("unity_animator_inspect", "/api/unity/animator"),
        ("unity_scriptables", "/api/unity/scriptables"),
        ("unity_scenes", "/api/unity/scenes"),
        ("unity_palette", "/api/unity/palette"),
        ("unity_build", "/api/unity/build"),
    ] {
        let reply = call(
            &backend,
            tool,
            json!({ "project": "px", "path": "Assets/a" }),
        );
        assert_eq!(reply["result"]["isError"], false, "{tool}");
        let seen = backend.seen.lock().unwrap().pop().unwrap();
        assert_eq!(
            (seen.method.as_str(), seen.path.as_str()),
            ("GET", path),
            "{tool}"
        );
        assert!(seen.query.contains(&("project", "px".to_string())));
    }
    let missing = call(&backend, "unity_prefab_inspect", json!({}));
    assert_eq!(missing["result"]["isError"], true);
}

#[test]
fn unity_palette_forwards_its_options() {
    let backend = fake(vec![]);
    let reply = call(
        &backend,
        "unity_palette",
        json!({ "palette": "#111111,#ffffff", "palette_file": "Assets/a.gpl", "tolerance": 4 }),
    );
    assert_eq!(reply["result"]["isError"], false);
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert!(seen
        .query
        .contains(&("palette", "#111111,#ffffff".to_string())));
    assert!(seen
        .query
        .contains(&("palette_file", "Assets/a.gpl".to_string())));
    assert!(seen.query.contains(&("tolerance", "4".to_string())));
}

#[test]
fn unity_profiler_record_posts_a_snapshot_and_validates() {
    let backend = fake(vec![]);
    let reply = call(
        &backend,
        "unity_profiler_record",
        json!({ "project": "px", "label": "lights", "frame_time_ms": 12.5, "gc_alloc_kb": 3, "draw_calls": 40 }),
    );
    assert_eq!(reply["result"]["isError"], false);
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/api/unity/profiler/snapshot")
    );
    let body = seen.body.unwrap();
    assert_eq!(body["label"], "lights");
    assert_eq!(body["frame_time_ms"], 12.5);
    assert_eq!(body["draw_calls"], 40);
    assert_eq!(body["project"], "px");
    for bad in [
        json!({ "gc_alloc_kb": 1 }),
        json!({ "frame_time_ms": -1, "gc_alloc_kb": 1 }),
    ] {
        let reply = call(&backend, "unity_profiler_record", bad);
        assert_eq!(reply["result"]["isError"], true);
    }
}

#[test]
fn unity_prefab_patch_posts_the_patches_and_requires_them() {
    let backend = fake(vec![]);
    let patches = json!([{ "file_id": "10", "property_path": "m_Name", "value": "Zed" }]);
    let reply = call(
        &backend,
        "unity_prefab_patch",
        json!({ "project": "px", "path": "Assets/a.prefab", "patches": patches, "dry_run": true }),
    );
    assert_eq!(reply["result"]["isError"], false);
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/api/unity/prefab/patch")
    );
    let body = seen.body.unwrap();
    assert_eq!(body["dry_run"], true);
    assert_eq!(body["project"], "px");
    assert_eq!(body["patches"], patches);
    let none = call(
        &backend,
        "unity_prefab_patch",
        json!({ "path": "Assets/a.prefab" }),
    );
    assert_eq!(none["result"]["isError"], true);
}

#[test]
fn unity_scriptable_table_needs_a_script_and_patch_posts_to_its_route() {
    let backend = fake(vec![]);
    let reply = call(
        &backend,
        "unity_scriptable_table",
        json!({ "project": "px", "script": "QuestDef" }),
    );
    assert_eq!(reply["result"]["isError"], false);
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("GET", "/api/unity/scriptables/table")
    );
    assert!(seen.query.contains(&("script", "QuestDef".to_string())));
    let missing = call(&backend, "unity_scriptable_table", json!({}));
    assert_eq!(missing["result"]["isError"], true);
    let patches = json!([{ "file_id": "1", "property_path": "reward", "value": "9" }]);
    let reply = call(
        &backend,
        "unity_scriptable_patch",
        json!({ "path": "Assets/a.asset", "patches": patches, "dry_run": true }),
    );
    assert_eq!(reply["result"]["isError"], false);
    let seen = backend.seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/api/unity/scriptable/patch")
    );
    assert_eq!(seen.body.unwrap()["dry_run"], true);
    let none = call(
        &backend,
        "unity_scriptable_patch",
        json!({ "path": "Assets/a.asset" }),
    );
    assert_eq!(none["result"]["isError"], true);
}

#[test]
fn every_advertised_tool_has_a_handler_and_every_handler_is_advertised() {
    let advertised: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    assert_eq!(advertised, ControlTool::LABELS);
}

#[test]
fn the_hand_written_schemas_name_the_limits_the_code_applies() {
    for tool in &TOOLS {
        let schema: serde_json::Value = serde_json::from_str(tool.schema).unwrap();
        let limit = &schema["properties"]["limit"];
        if !limit.is_null() {
            assert_eq!(limit["maximum"], MAX_LIMIT, "{}", tool.name);
            assert_eq!(
                limit["description"],
                format!("Maximum entries returned (default {DEFAULT_LIMIT})."),
                "{}",
                tool.name
            );
        }
        let when = &schema["properties"]["when"];
        if !when.is_null() {
            assert_eq!(
                when["enum"],
                serde_json::json!(aidp_api_types::models::enums::update_when::UpdateWhen::LABELS),
                "{}",
                tool.name
            );
        }
    }
}
