use super::*;
use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_gateway_base::models::constants::session_sql::SELECT_PURGEABLE_SESSIONS;
use aidp_gateway_base::models::launch::Launch;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_gateway_base::models::token_totals::TokenTotals;
use aidp_gateway_base::models::worktree_refused::WorktreeRefused;
use aidp_gateway_base::store::append_jsonl;
use aidp_gateway_base::store::write_json;
use aidp_testkit::recording_writer::RecordingWriter;
use aidp_testkit::wait::wait_until;
use aidp_testkit::{fake_git::FakeGit, temp_workspace::TempWorkspace};
use std::io::Write;

/// Pause between two probes of a held child's release flag.
const HELD_CHILD_POLL: Duration = Duration::from_millis(20);
const OVERSIZE_IMAGE_BYTES: usize = 5 * 1024 * 1024 + 1;
const SCRATCH_NAME: &str = "archive-scratch";
const VERBATIM_WORKTREE: &str = r"\\?\D:\AIDP\Vault\Pipelines\PixelHood\GH-477\.worktree";
const PLAIN_WORKTREE: &str = r"D:\AIDP\Vault\Pipelines\PixelHood\GH-477\.worktree";
const VERBATIM_MARKER_ESCAPED: &str = r"\\\\?\\";
#[test]
fn an_unreadable_sessions_table_is_not_an_empty_one() {
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    database
        .write(|transaction| {
            transaction.execute_batch(
                "DROP TABLE IF EXISTS session_queue; DROP TABLE IF EXISTS sessions;",
            )?;
            Ok(())
        })
        .unwrap();

    assert!(crate::session_db::workspace_in_use(&database, "key", "id").is_err());
    assert!(crate::session_db::queued_launches(&database).is_err());
    assert!(crate::session_db::queue_row_ids(&database).is_err());
    assert!(crate::session_db::exists(&database, "id").is_err());
}

#[test]
fn validators_accept_dispatcher_defaults() {
    let cfg = aidp_tickets::config::DispatcherConfig::default();
    assert!(validate_model(&cfg.model).is_ok());
    assert!(validate_permission_mode(&cfg.permission_mode).is_ok());
    for m in ["sonnet", "opus", "haiku", "claude-opus-4-1"] {
        assert!(validate_model(m).is_ok(), "{m}");
    }
    for e in EFFORTS {
        assert!(validate_effort(e).is_ok(), "{e}");
    }
    for p in PermissionMode::OFFERED.map(PermissionMode::as_wire_str) {
        assert!(validate_permission_mode(p).is_ok(), "{p}");
    }
}

#[test]
fn validate_model_rejects_shell_metacharacters() {
    let long = "a".repeat(65);
    for bad in [
        "sonnet\" & echo X & rem \"",
        "a|b",
        "a^b",
        "a<b",
        "a>b",
        "a%b",
        "a b",
        "a\nb",
        "-leading",
        ".leading",
        "",
        long.as_str(),
    ] {
        let e = validate_model(bad).expect_err(bad).to_string();
        assert!(e.contains("model"), "{e}");
        assert!(!e.contains('\n'), "{e}");
    }
    assert!(validate_model(&"a".repeat(64)).is_ok());
}

/// Any provider's level passes (its catalog decides), a shell metacharacter never does.
#[test]
fn validate_effort_takes_provider_levels_and_refuses_metacharacters() {
    for level in ["ultra", "minimal", "none"] {
        assert!(validate_effort(level).is_ok(), "{level}");
    }
    for bad in ["a b", "a|b", "-x", ""] {
        let e = validate_effort(bad).expect_err(bad).to_string();
        assert!(e.contains("effort"), "{e}");
    }
}

/// An OpenAI-compatible router's `auto:smart` is a model; an empty part is not.
#[test]
fn validate_model_takes_a_router_id_with_a_colon() {
    assert!(validate_model("auto:smart").is_ok());
    for bad in ["auto:", ":smart", "a::b"] {
        assert!(validate_model(bad).is_err(), "{bad}");
    }
}

/// The pre-neutral spellings still validate and launch the same mode, recorded under the neutral name.
#[test]
fn legacy_permission_mode_spellings_validate_and_resolve() {
    for (legacy, mode) in [
        ("default", PermissionMode::Default),
        ("acceptEdits", PermissionMode::AcceptEdits),
        ("bypassPermissions", PermissionMode::Bypass),
        ("dontAsk", PermissionMode::DontAsk),
    ] {
        assert!(validate_permission_mode(legacy).is_ok(), "{legacy}");
        assert_eq!(launch_permission_mode(Some(legacy), false).unwrap(), mode);
    }
}

#[test]
fn validate_permission_mode_error_names_all_values() {
    let e = validate_permission_mode("turbo").unwrap_err().to_string();
    for v in PermissionMode::OFFERED.map(PermissionMode::as_wire_str) {
        assert!(e.contains(v), "{e}");
    }
}

/// A fully-populated record so tests don't have to spell out every field.
fn sample_record() -> SessionRecord {
    serde_json::from_value(json!({
        "id": "sess-1",
        "projectId": "proj-uuid-1234",
        "projectName": "Cheat Profile Service",
        "cwd": "/tmp/cheat-profile-service",
        "engine": "v7",
        "templateId": "dev-aidp",
        "target": "PIXEL-9999",
        "prompt": "run pipeline v7 dev-aidp PIXEL-9999",
        "permissionMode": "default",
        "status": "done",
        "startedAt": "2026-09-04T09:00:00Z",
        "endedAt": "2026-09-04T09:05:00Z",
        "turns": 2,
        "origin": { "kind": "ui" },
        "autoClose": false,
        "eventCount": 3,
        "title": "Nightly regression run",
        "pinned": false,
        "archived": false,
        "unread": false,
    }))
    .expect("sample record must deserialize")
}

/// The exact 17 keys found in the session files already on disk in
/// `~/.aidp/gateway/sessions/`, with none of the Lot 1a additions. A
/// field without a serde default would turn this whole record into
/// `None` at load time (see `SessionManager::load`), silently dropping
/// the session from the index, the API and the viewer.
#[test]
fn old_record_json_still_deserializes() {
    let legacy = json!({
        "autoClose": false,
        "cwd": "/tmp/some-project",
        "endedAt": "2026-09-01T10:05:00Z",
        "engine": "v7",
        "eventCount": 12,
        "exitCode": 0,
        "id": "legacy-session-1",
        "model": "claude-sonnet-4",
        "origin": { "kind": "cli" },
        "permissionMode": "default",
        "projectId": "proj-legacy",
        "projectName": "Legacy Project",
        "prompt": "run pipeline v7 dev PIXEL-1",
        "resumedFrom": null,
        "startedAt": "2026-09-01T10:00:00Z",
        "status": "done",
        "turns": 3,
    });
    // Exactly 17 keys — a canary in case a future edit adds one to the fixture.
    assert_eq!(legacy.as_object().unwrap().len(), 17);

    let rec: SessionRecord =
        serde_json::from_value(legacy).expect("legacy 17-key record must still deserialize");
    assert_eq!(rec.title, None);
    assert!(!rec.pinned);
    assert!(!rec.archived);
    assert!(!rec.unread);
}

#[test]
fn lot_1a_record_json_deserializes_without_start_sha() {
    let json = json!({
        "id": "sess-2",
        "projectId": "proj-2",
        "projectName": "Some Project",
        "cwd": "/tmp/some-project",
        "engine": "v7",
        "prompt": "run pipeline v7 dev PIXEL-2",
        "permissionMode": "default",
        "status": "done",
        "startedAt": "2026-09-05T10:00:00Z",
        "origin": { "kind": "ui" },
        "autoClose": false,
        "eventCount": 1,
        "title": "A run",
        "pinned": true,
        "archived": false,
        "unread": true,
    });
    let rec: SessionRecord =
        serde_json::from_value(json).expect("lot 1a record without startSha must deserialize");
    assert_eq!(rec.start_sha, None);
}

#[test]
fn start_sha_round_trips_and_is_omitted_when_none() {
    let mut rec = sample_record();
    rec.start_sha = Some("abc123".to_string());
    let value = serde_json::to_value(&rec).expect("serialize");
    assert_eq!(value["startSha"], json!("abc123"));

    let rec2: SessionRecord =
        serde_json::from_value(value).expect("record with startSha must deserialize");
    assert_eq!(rec2.start_sha, Some("abc123".to_string()));

    let mut rec3 = sample_record();
    rec3.start_sha = None;
    let value3 = serde_json::to_value(&rec3).expect("serialize");
    assert!(
        !value3.as_object().unwrap().contains_key("startSha"),
        "start_sha=None must be omitted from JSON, got: {value3}"
    );
}

#[test]
fn matches_q_is_case_insensitive_and_hits_each_searched_field() {
    let rec = sample_record();

    // title
    assert!(matches_q(&rec, "NIGHTLY"));
    // templateId
    assert!(matches_q(&rec, "dev-aidp"));
    // target
    assert!(matches_q(&rec, "pixel-9999"));
    // projectName
    assert!(matches_q(&rec, "cheat PROFILE"));

    // projectId (an opaque uuid) must NOT be searched.
    assert!(!matches_q(&rec, "proj-uuid-1234"));
    // Unrelated needle misses.
    assert!(!matches_q(&rec, "something-else"));

    // Empty / whitespace-only needle matches everything.
    assert!(matches_q(&rec, ""));
    assert!(matches_q(&rec, "   "));
}

#[test]
fn render_markdown_covers_every_event_kind_without_panicking() {
    let rec = sample_record();
    let events = vec![
        json!({ "kind": "system", "subtype": "init", "model": "claude-sonnet-4" }),
        json!({ "kind": "text", "text": "TEXT_MARKER hello" }),
        json!({ "kind": "thinking", "text": "THINKING_MARKER pondering" }),
        json!({ "kind": "tool_use", "toolUseId": "t1", "name": "Read", "input": { "path": "a.rs" } }),
        json!({ "kind": "tool_result", "toolUseId": "t1", "content": "RESULT_MARKER ok", "isError": false }),
        json!({ "kind": "turn_end", "result": "TURNEND_MARKER done", "isError": false }),
        json!({ "kind": "question", "toolUseId": "t2", "questions": [{ "question": "Proceed?" }] }),
        json!({ "kind": "user_reply", "toolUseId": "t2", "answers": { "Proceed?": { "answer": "yes" } } }),
        json!({ "kind": "workflow_progress", "runId": "wf_b0f2b915-acb", "phase": "plan", "label": "plan", "agent": "ac282ab00979a4a7a", "status": "started" }),
        json!({ "kind": "user_message", "text": "USERMSG_MARKER go ahead" }),
        json!({ "kind": "log", "text": "LOG_MARKER a log line" }),
        json!({ "kind": "raw", "raw": { "type": "unhandled_type" } }),
        json!({ "kind": "error", "message": "ERROR_MARKER boom" }),
        // Missing fields entirely — must not panic, must not index a Value with [].
        json!({ "kind": "tool_use" }),
        json!({ "kind": "tool_result" }),
        // Unknown kind — must fall back to a fenced JSON dump, not panic.
        json!({ "kind": "mystery_kind", "anything": 1 }),
        // No "kind" at all.
        json!({}),
    ];

    let md = render_markdown(&rec, &events);

    assert!(!md.is_empty());
    assert!(md.contains("Nightly regression run"));
    for marker in [
        "TEXT_MARKER",
        "THINKING_MARKER",
        "RESULT_MARKER",
        "TURNEND_MARKER",
        "USERMSG_MARKER",
        "LOG_MARKER",
        "ERROR_MARKER",
    ] {
        assert!(
            md.contains(marker),
            "expected marker {marker:?} in rendered markdown:\n{md}"
        );
    }
    assert!(md.contains("Tool call: Read"));
    assert!(md.contains("Proceed?"));
    assert!(md.contains("unhandled_type"));
    assert!(md.contains("mystery_kind"));
    assert!(md.contains("wf_b0f2b915-acb"));
    assert!(md.contains("ac282ab00979a4a7a"));
}

/// A `SessionRecord` JSON literal in the shape written before Lot 4a
/// (no queue-related field was ever added to `SessionRecord` itself, but
/// this guards the general contract from `old_record_json_still_deserializes`
/// against a future field slipping in without a serde default).
#[test]
fn lot_4a_record_json_deserializes_without_any_new_field() {
    let json = json!({
        "id": "sess-4a",
        "projectId": "proj-4a",
        "projectName": "Some Project",
        "cwd": "/tmp/some-project",
        "engine": "v7",
        "prompt": "run pipeline v7 dev PIXEL-4",
        "permissionMode": "default",
        "status": "done",
        "startedAt": "2026-09-10T10:00:00Z",
        "origin": { "kind": "ui" },
        "autoClose": false,
        "eventCount": 1,
    });
    let rec: SessionRecord =
        serde_json::from_value(json).expect("a pre-Lot-4a record must still deserialize");
    assert_eq!(rec.id, "sess-4a");
    assert_eq!(rec.status, SessionStatus::Done);
}

#[test]
fn start_request_deserializes_without_priority() {
    let body = json!({
        "projectId": "p1",
        "templateId": "dev",
    });
    let req: StartRequest =
        serde_json::from_value(body).expect("body without priority must deserialize");
    assert_eq!(req.priority, None);
}

#[test]
fn start_request_round_trips_through_json() {
    let req = StartRequest {
        project_id: "p1".to_string(),
        template_id: Some("dev".to_string()),
        priority: Some(3),
        ..Default::default()
    };
    let value = serde_json::to_value(&req).expect("serialize");
    let req2: StartRequest = serde_json::from_value(value).expect("deserialize");
    assert_eq!(req2.project_id, "p1");
    assert_eq!(req2.template_id.as_deref(), Some("dev"));
    assert_eq!(req2.priority, Some(3));
}

#[test]
fn launch_to_json_exposes_id_and_status_for_both_variants() {
    let mut rec = sample_record();
    rec.id = "sess-launch".to_string();
    rec.status = SessionStatus::Running;
    let started = Launch::Started(Box::new(rec.clone()));
    assert_eq!(started.id(), "sess-launch");
    assert_eq!(started.status(), "running");
    assert_eq!(started.record().map(|r| r.id.clone()), Some(rec.id));
    let started_json = started.to_json();
    assert_eq!(started_json["id"], json!("sess-launch"));
    assert_eq!(started_json["status"], json!("running"));

    let queued = QueuedLaunch {
        id: "q-1".to_string(),
        project_id: "p1".to_string(),
        project_name: "Project One".to_string(),
        template_id: Some("dev".to_string()),
        target: None,
        engine: "v7".to_string(),
        priority: 0,
        status: "queued".to_string(),
        queued_at: "2026-09-10T00:00:00.000Z".to_string(),
        origin: Origin::new("api"),
        workspace_key: None,
        reason: None,
        request: json!({ "secret": "do-not-expose" }),
    };
    let launch = Launch::Queued(Box::new(queued));
    assert_eq!(launch.id(), "q-1");
    assert_eq!(launch.status(), "queued");
    assert!(launch.record().is_none());
    let queued_json = launch.to_json();
    assert_eq!(queued_json["id"], json!("q-1"));
    assert_eq!(queued_json["status"], json!("queued"));
    assert!(
        queued_json.get("request").is_none(),
        "Launch::Queued.to_json() must never expose the raw request"
    );
}

#[test]
fn purge_orphaned_removes_only_orphaned_records_and_their_files() {
    let _ws = TempWorkspace::new("gateway-purge-test");
    let base = _ws.path();
    let state_dir = base.join("state");
    let sessions_dir = state_dir.join("sessions");
    ensure_dir(&sessions_dir);

    let write_rec = |id: &str, status: SessionStatus| {
        let mut rec = sample_record();
        rec.id = id.to_string();
        rec.status = status;
        write_json(&sessions_dir.join(format!("{id}.json")), &rec).unwrap();
        append_jsonl(
            &sessions_dir.join(format!("{id}.events.jsonl")),
            &json!({ "kind": "log", "text": "x" }),
        );
    };
    // One orphaned, one done, one orphaned — deliberately out of sorted
    // order so the test also proves purge_orphaned sorts its result.
    write_rec("orphan-b", SessionStatus::Orphaned);
    write_rec("keep-me", SessionStatus::Done);
    write_rec("orphan-a", SessionStatus::Orphaned);

    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let mgr = SessionManager::load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );

    let purged = mgr.purge_orphaned();
    assert_eq!(purged, vec!["orphan-a".to_string(), "orphan-b".to_string()]);

    assert!(mgr.get("keep-me").is_some());
    assert!(mgr.get("orphan-a").is_none());
    assert!(mgr.get("orphan-b").is_none());

    assert!(sessions_dir.join("orphan-a.json").exists());
    assert!(!sessions_dir.join("orphan-a.events.jsonl").exists());
    assert!(sessions_dir.join("orphan-b.json").exists());
    assert!(!sessions_dir.join("orphan-b.events.jsonl").exists());
    assert!(sessions_dir.join("keep-me.json").exists());
}

#[test]
fn start_request_deserializes_without_context_from() {
    let body = json!({
        "projectId": "p1",
        "templateId": "dev",
    });
    let req: StartRequest =
        serde_json::from_value(body).expect("body without contextFrom must deserialize");
    assert_eq!(req.context_from, None);
}

#[test]
fn session_record_deserializes_without_chain_fields() {
    // A pre-Lot-6a record: the exact 17-key legacy shape used by
    // `old_record_json_still_deserializes`, with none of the Lot 6a
    // additions.
    let legacy = json!({
        "autoClose": false,
        "cwd": "/tmp/some-project",
        "endedAt": "2026-09-01T10:05:00Z",
        "engine": "v7",
        "eventCount": 12,
        "exitCode": 0,
        "id": "legacy-session-1",
        "model": "claude-sonnet-4",
        "origin": { "kind": "cli" },
        "permissionMode": "default",
        "projectId": "proj-legacy",
        "projectName": "Legacy Project",
        "prompt": "run pipeline v7 dev PIXEL-1",
        "resumedFrom": null,
        "startedAt": "2026-09-01T10:00:00Z",
        "status": "done",
        "turns": 3,
    });
    let rec: SessionRecord =
        serde_json::from_value(legacy).expect("a pre-Lot-6a record must still deserialize");
    assert_eq!(rec.context_from, None);
    assert_eq!(rec.chain_depth, None);
}

#[test]
fn build_prompt_unchanged_without_context() {
    let req = StartRequest {
        project_id: "p1".to_string(),
        template_id: Some("dev-aidp".to_string()),
        target: Some("PIXEL-1".to_string()),
        context_from: None,
        ..Default::default()
    };
    let prompt = build_prompt(&req, "v7", "v7");
    let expected = format!(
        "/run-pipeline-{} dev-aidp PIXEL-1\nThe template and target above are final: do not ask which template or target to use.",
        "v7"
    );
    assert_eq!(prompt, expected);
}

/// A `StartRequest` posted without `autoApproveGates` / `inputsFile`
/// (Lot 9a) must still deserialize — existing viewers and scripts that
/// POST `/api/sessions` without them keep working unchanged.
#[test]
fn start_request_without_the_new_fields_still_deserializes() {
    let req: StartRequest = serde_json::from_str(r#"{"projectId":"p1","templateId":"dev-csharp"}"#)
        .expect("a request without the new fields must still deserialize");
    assert_eq!(req.auto_approve_gates, None);
    assert_eq!(req.inputs_file, None);
}

#[test]
fn build_prompt_mentions_the_inputs_file() {
    let path = "C:/v/TODO/.state/launch/PIXEL-1.inputs.json";
    let req = StartRequest {
        project_id: "p1".to_string(),
        template_id: Some("dev-aidp".to_string()),
        target: Some("PIXEL-1".to_string()),
        inputs_file: Some(path.to_string()),
        ..Default::default()
    };
    let prompt = build_prompt(&req, "v7", "v7");
    assert!(prompt.contains(path));
    assert!(prompt.contains("--inputs-file"));

    let req_without = StartRequest {
        project_id: "p1".to_string(),
        template_id: Some("dev-aidp".to_string()),
        target: Some("PIXEL-1".to_string()),
        ..Default::default()
    };
    let prompt_without = build_prompt(&req_without, "v7", "v7");
    assert!(!prompt_without.contains(path));
    assert!(!prompt_without.contains("--inputs-file"));
}

#[test]
fn decide_chain_admits_increments_and_refuses_cycles() {
    assert_eq!(
        decide_chain("child", &[], 0),
        ChainDecision::Admit { depth: 1 }
    );

    // Simulates the real call site (SessionManager::start): the child id
    // is minted before the admission check and passed in as `child_id`,
    // so a self-cycle (this id already present in the parent's ancestry
    // — an id reused/looped scenario) is actually detected here rather
    // than only when it recurs deeper in `ancestry`.
    let ancestry = vec!["a".to_string(), "child".to_string(), "b".to_string()];
    assert_eq!(
        decide_chain("child", &ancestry, 0),
        ChainDecision::Cycle("child".to_string())
    );

    assert_eq!(
        decide_chain("child", &[], MAX_CHAIN_DEPTH),
        ChainDecision::TooDeep {
            depth: MAX_CHAIN_DEPTH + 1,
            max: MAX_CHAIN_DEPTH
        }
    );
}

#[test]
fn resolve_cap_uses_override_when_set_and_parsable() {
    assert_eq!(resolve_cap(Some("7".to_string())), 7);
}

#[test]
fn resolve_cap_falls_back_to_default_for_unparsable_or_absent() {
    assert_eq!(
        resolve_cap(Some("not-a-number".to_string())),
        MAX_CHAIN_DEPTH
    );
    assert_eq!(resolve_cap(None), MAX_CHAIN_DEPTH);
}

#[test]
fn inherit_budget_prefers_request_then_parent() {
    assert_eq!(inherit_budget(Some(5.0), Some(2.0)), Some(2.0));
    assert_eq!(inherit_budget(Some(5.0), None), Some(5.0));
    assert_eq!(inherit_budget(None, None), None);
}

/// Stores `launch` as a queued session with its replay row, as `start` does when it queues.
fn enqueue_session(manager: &SessionManager, launch: QueuedLaunch) -> QueuedLaunch {
    let mut record = sample_record();
    record.id = launch.id.clone();
    record.project_id = launch.project_id.clone();
    record.project_name = launch.project_name.clone();
    record.engine = launch.engine.clone();
    record.status = SessionStatus::Queued;
    manager.queue.enqueue(launch, &record).expect("enqueued")
}

#[test]
fn dequeue_next_starts_nothing_once_shutdown_has_begun() {
    let workspace = TempWorkspace::new("gateway-shutdown-dequeue-test");
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    ensure_dir(&state_dir);
    ensure_dir(&project_dir);
    let missing_claude = workspace.path().join("missing-claude.cmd");
    let _env =
        aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", missing_claude.to_str().unwrap());

    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let manager = SessionManager::load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );
    enqueue_session(
        &manager,
        QueuedLaunch {
            id: "queued-during-shutdown".to_string(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            template_id: None,
            target: None,
            engine: "prompt".to_string(),
            priority: 0,
            status: "queued".to_string(),
            queued_at: now_iso(),
            origin: Origin::new("api"),
            workspace_key: None,
            reason: None,
            request: json!({ "projectId": project.id, "prompt": "hello" }),
        },
    );

    manager.shutdown();
    manager.dequeue_next(&project_workspace(&project.path).key(), &project.id);

    assert_eq!(
        manager.queue_depth(),
        1,
        "the queued launch must stay queued"
    );
    assert!(lock(&manager.index).is_empty(), "no session may start");
}

#[test]
fn start_refuses_a_new_launch_once_shutdown_has_begun() {
    let workspace = TempWorkspace::new("gateway-shutdown-start-test");
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    ensure_dir(&state_dir);
    ensure_dir(&project_dir);
    let missing_claude = workspace.path().join("missing-claude.cmd");
    let _env =
        aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", missing_claude.to_str().unwrap());

    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let manager = SessionManager::load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );

    manager.shutdown();
    let result = manager.start(StartRequest {
        project_id: project.id,
        prompt: Some("hello".to_string()),
        ..Default::default()
    });
    let Err(err) = result else {
        panic!("start must refuse a launch once shutdown has begun");
    };

    assert_eq!(
        err.to_string(),
        aidp_core::domain_error::SHUTTING_DOWN_ERROR
    );
    assert_eq!(manager.queue_depth(), 0, "no launch may be queued either");
    assert!(lock(&manager.index).is_empty(), "no session may start");
}

const WORKSPACE_TAG: &str = "gateway-capture-run-id";
const CAPTURED_SESSION_ID: &str = "sess-capture";
const FIRST_RUN_ID: &str = "20261001-081734-9124";
const LATER_RUN_ID: &str = "20261001-090000-abcd";
const UNKNOWN_SESSION_ID: &str = "sess-unknown";

/// A manager holding one stored session that has no run id yet.
fn manager_with_session(ws: &TempWorkspace) -> Arc<SessionManager> {
    let state_dir = ws.path().join("state");
    let sessions_dir = state_dir.join("sessions");
    ensure_dir(&sessions_dir);
    let mut rec = sample_record();
    rec.id = CAPTURED_SESSION_ID.to_string();
    rec.workflow_run_id = None;
    write_json(
        &sessions_dir.join(format!("{CAPTURED_SESSION_ID}.json")),
        &rec,
    )
    .unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    SessionManager::load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    )
}

/// The first captured run id is stored on the session.
#[test]
fn capture_run_id_stores_the_first_run_id() {
    let ws = TempWorkspace::new(WORKSPACE_TAG);
    let mgr = manager_with_session(&ws);
    mgr.capture_run_id(CAPTURED_SESSION_ID, FIRST_RUN_ID.to_string());
    let rec = mgr.get(CAPTURED_SESSION_ID).unwrap();
    assert_eq!(rec.workflow_run_id.as_deref(), Some(FIRST_RUN_ID));
}

/// A later run id does not replace the first one.
#[test]
fn capture_run_id_ignores_a_later_run_id() {
    let ws = TempWorkspace::new(WORKSPACE_TAG);
    let mgr = manager_with_session(&ws);
    mgr.capture_run_id(CAPTURED_SESSION_ID, FIRST_RUN_ID.to_string());
    mgr.capture_run_id(CAPTURED_SESSION_ID, LATER_RUN_ID.to_string());
    let rec = mgr.get(CAPTURED_SESSION_ID).unwrap();
    assert_eq!(rec.workflow_run_id.as_deref(), Some(FIRST_RUN_ID));
}

/// Capturing for an unknown session changes nothing and does not panic.
#[test]
fn capture_run_id_on_unknown_session_is_a_no_op() {
    let ws = TempWorkspace::new(WORKSPACE_TAG);
    let mgr = manager_with_session(&ws);
    mgr.capture_run_id(UNKNOWN_SESSION_ID, FIRST_RUN_ID.to_string());
    assert!(mgr.get(UNKNOWN_SESSION_ID).is_none());
    let rec = mgr.get(CAPTURED_SESSION_ID).unwrap();
    assert!(rec.workflow_run_id.is_none());
}

#[test]
fn record_json_without_workspace_deserializes_with_no_workspace() {
    let rec = sample_record();
    assert_eq!(rec.workspace, None);
    assert!(rec.warnings.is_empty());
    let value = serde_json::to_value(&rec).expect("serialize");
    assert!(value.get("workspace").is_none());
    assert!(value.get("warnings").is_none());
}

const SESSION_ID_VALUE: &str = "provider-sid";
const NEUTRAL_SESSION_ID_KEY: &str = "providerSessionId";
const LEGACY_SESSION_ID_KEY: &str = "claudeSessionId";

/// A row with only the legacy key resumes; a record serializes both keys with one value.
#[test]
fn provider_session_id_reads_the_legacy_key_and_writes_both() {
    let mut value = serde_json::to_value(sample_record()).expect("serialize");
    value[LEGACY_SESSION_ID_KEY] = SESSION_ID_VALUE.into();
    let old: SessionRecord = serde_json::from_value(value).expect("old row");
    assert_eq!(
        old.session_id_for_resume().as_deref(),
        Some(SESSION_ID_VALUE)
    );
    let mut rec = sample_record();
    rec.provider_session_id = Some(SESSION_ID_VALUE.to_string());
    rec.claude_session_id = Some(SESSION_ID_VALUE.to_string());
    let value = serde_json::to_value(&rec).expect("serialize");
    assert_eq!(value[NEUTRAL_SESSION_ID_KEY], SESSION_ID_VALUE);
    assert_eq!(value[LEGACY_SESSION_ID_KEY], SESSION_ID_VALUE);
}

#[test]
fn legacy_record_without_workspace_is_keyed_by_its_cwd() {
    let rec = sample_record();
    assert_eq!(
        workspace_key_of(&rec),
        project_workspace(&rec.cwd).key(),
        "a record saved before workspaces keeps the checkout key"
    );
}

#[test]
fn record_workspace_round_trips_through_json() {
    let mut rec = sample_record();
    rec.workspace = Some(Workspace {
        kind: WorkspaceKind::Ticket,
        path: PathBuf::from("/vault/Pipelines/repo/LOC-1/.worktree"),
        branch: Some("feat/LOC-1".to_string()),
        name: None,
    });
    let value = serde_json::to_value(&rec).expect("serialize");
    let back: SessionRecord = serde_json::from_value(value).expect("deserialize");
    assert_eq!(back.workspace, rec.workspace);
    assert_eq!(
        workspace_key_of(&back),
        rec.workspace.as_ref().unwrap().key()
    );
}

#[test]
fn start_request_without_worktree_keeps_the_project_behaviour() {
    let req: StartRequest = serde_json::from_value(json!({
        "projectId": "p1",
        "prompt": "hello",
    }))
    .expect("body without worktree must deserialize");
    assert_eq!(req.worktree, None);
}

#[test]
fn it_start_request_carries_the_worktree_key() {
    let req: StartRequest = serde_json::from_value(json!({
        "projectId": "p1",
        "worktree": "LOC-62",
    }))
    .expect("deserialize");
    assert_eq!(req.worktree.as_deref(), Some("LOC-62"));
}

#[test]
fn worktree_refused_keeps_its_slug_through_anyhow() {
    let error = anyhow::Error::new(WorktreeRefused {
        slug: "branch-checked-out-elsewhere",
        detail: "branch already checked out".to_string(),
    });
    let refused = error
        .downcast_ref::<WorktreeRefused>()
        .expect("typed error survives anyhow");
    assert_eq!(refused.slug, "branch-checked-out-elsewhere");
}

struct HeldStdout(Arc<AtomicBool>);

impl std::io::Read for HeldStdout {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        while !self.0.load(Ordering::SeqCst) {
            thread::sleep(HELD_CHILD_POLL);
        }
        Ok(0)
    }
}

struct HeldChild {
    released: Arc<AtomicBool>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl SpawnedChild for HeldChild {
    fn take_stdout(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        Some(Box::new(HeldStdout(self.released.clone())))
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(RecordingWriter(self.written.clone())))
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.released.load(Ordering::SeqCst).then_some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.released.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Spawns children that stay alive until killed and record what is written to their stdin.
#[derive(Default)]
struct HeldRunner {
    git: FakeGit,
    stdin_logs: Mutex<Vec<Arc<Mutex<Vec<u8>>>>>,
}

impl ProcessRunner for HeldRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.git.output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let written = Arc::new(Mutex::new(Vec::new()));
        lock(&self.stdin_logs).push(written.clone());
        Ok(Box::new(HeldChild {
            released: Arc::new(AtomicBool::new(false)),
            written,
        }))
    }
}

fn held_manager(label: &str) -> (TempWorkspace, Arc<SessionManager>, String, Arc<HeldRunner>) {
    let workspace = TempWorkspace::new(label);
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    ensure_dir(&state_dir);
    ensure_dir(&project_dir);
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let runner = Arc::new(HeldRunner::default());
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        runner.clone(),
    );
    (workspace, manager, project.id, runner)
}

fn prompt_request(project_id: &str, mode: Option<&str>) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some("hello".to_string()),
        permission_mode: mode.map(str::to_string),
        origin: Some(Origin::new("api")),
        ..Default::default()
    }
}

#[test]
fn auto_title_is_the_first_non_blank_line_cut_to_sixty_characters() {
    assert_eq!(
        auto_title(Some("\n  \n  Fix the build  \nsecond")),
        Some("Fix the build".to_string())
    );
    let long = "x".repeat(100);
    assert_eq!(
        auto_title(Some(&long)).map(|title| title.chars().count()),
        Some(60)
    );
    assert_eq!(auto_title(Some("   \n ")), None);
    assert_eq!(auto_title(None), None);
}

#[test]
fn a_given_title_wins_over_the_prompt() {
    let mut req = StartRequest {
        prompt: Some("derive me".to_string()),
        ..Default::default()
    };
    assert_eq!(resolve_title(&req), Some("derive me".to_string()));
    req.title = Some("  Chosen  ".to_string());
    assert_eq!(resolve_title(&req), Some("Chosen".to_string()));
    req.title = Some("   ".to_string());
    assert_eq!(resolve_title(&req), Some("derive me".to_string()));
}

#[test]
fn kind_is_free_for_a_viewer_prompt_session_only() {
    let mut rec = sample_record();
    assert_eq!(rec.kind(), None);
    rec.engine = ENGINE_PROMPT.to_string();
    assert_eq!(rec.kind(), Some(SessionKind::Free));
    rec.origin = Origin::new("api");
    assert_eq!(rec.kind(), None);
}

#[test]
fn a_record_saved_before_workspaces_loads_without_one() {
    let rec = sample_record();
    assert!(rec.workspace.is_none());
    let value = serde_json::to_value(&rec).expect("serialize");
    assert!(value.get("workspace").is_none());
}

#[test]
fn start_request_reads_the_workspace_title_and_external_fields() {
    let req: StartRequest = serde_json::from_value(json!({
        "projectId": "p",
        "workspace": { "kind": "scratch", "name": "try-it" },
        "title": "T",
        "external": true,
    }))
    .expect("deserialize");
    let workspace = req.workspace.expect("workspace");
    assert_eq!(workspace.kind, WorkspaceKind::Scratch);
    assert_eq!(workspace.name.as_deref(), Some("try-it"));
    assert_eq!(req.title.as_deref(), Some("T"));
    assert_eq!(req.external, Some(true));
}

#[test]
fn a_plan_session_starts_beside_a_running_writer() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-plan-lane");
    let writer = manager
        .start(prompt_request(&project_id, None))
        .expect("writer");
    assert!(matches!(writer, Launch::Started(_)));
    let second_writer = manager
        .start(prompt_request(&project_id, None))
        .expect("second writer");
    assert!(matches!(second_writer, Launch::Queued(_)));
    let plan = manager
        .start(prompt_request(&project_id, Some("plan")))
        .expect("plan session");
    assert!(matches!(plan, Launch::Started(_)));
}

#[test]
fn an_oversize_attachment_is_refused_before_anything_reaches_stdin() {
    use base64::Engine;
    let (_workspace, manager, project_id, runner) = held_manager("gw-attachment-limit");
    let Launch::Started(rec) = manager
        .start(prompt_request(&project_id, None))
        .expect("start")
    else {
        panic!("expected a started session");
    };
    wait_until(
        "the first prompt was never written",
        Duration::from_secs(5),
        || !lock(&lock(&runner.stdin_logs)[0]).is_empty(),
    );
    let written_before = lock(&lock(&runner.stdin_logs)[0]).len();
    let data = base64::engine::general_purpose::STANDARD.encode(vec![0u8; OVERSIZE_IMAGE_BYTES]);
    let error = manager
        .reply(
            &rec.id,
            &json!({ "text": "see", "attachments": [{ "mediaType": "image/png", "dataBase64": data }] }),
        )
        .expect_err("oversize image must be refused");
    let refusal = error.downcast_ref::<ApiRefusal>().expect("typed refusal");
    assert_eq!(
        refusal.status,
        aidp_gateway_base::models::enums::api_status::ApiStatus::BadRequest
    );
    assert!(
        refusal.message.contains("attachments[0]"),
        "{}",
        refusal.message
    );
    assert_eq!(lock(&lock(&runner.stdin_logs)[0]).len(), written_before);
    manager.cancel(&rec.id).ok();
}

#[test]
fn a_queued_writer_is_dequeued_while_a_plan_session_runs_on_its_workspace() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-dequeue-lane");
    let plan = manager
        .start(prompt_request(
            &project_id,
            Some(PermissionMode::Plan.as_wire_str()),
        ))
        .expect("plan session");
    assert!(matches!(plan, Launch::Started(_)));
    let project = manager.projects.get(&project_id).expect("project");
    let workspace_key = project_workspace(&project.path).key();
    enqueue_session(
        &manager,
        QueuedLaunch {
            id: "queued-writer".to_string(),
            project_id: project_id.clone(),
            project_name: project.name,
            template_id: None,
            target: None,
            engine: ENGINE_PROMPT.to_string(),
            priority: 0,
            status: SessionStatus::Queued.as_str().to_string(),
            queued_at: now_iso(),
            origin: Origin::new("api"),
            workspace_key: Some(workspace_key.clone()),
            reason: None,
            request: serde_json::to_value(prompt_request(&project_id, None)).expect("request"),
        },
    );

    manager.dequeue_next(&workspace_key, &project_id);

    assert_eq!(manager.queue_depth(), 0, "the writer must leave the queue");
    assert_eq!(
        manager.running_count(),
        2,
        "the writer must start beside the plan session"
    );
}

/// A done session record bound to a scratch worktree of a fresh git project.
fn scratch_session(
    manager: &SessionManager,
    git: &FakeGit,
    project_id: &str,
    id: &str,
) -> Workspace {
    let project = manager.projects.get(project_id).expect("project");
    let project_dir = PathBuf::from(&project.path);
    let scratch_path = project_dir.join("scratch-tree");
    if !project_dir.join(".git").exists() {
        git.seed(&project_dir, None, "master", &[]);
        let branch = worktrees::scratch_branch_for(SCRATCH_NAME);
        let path = scratch_path.to_string_lossy().to_string();
        git.run(&project_dir, &["worktree", "add", "-b", &branch, &path])
            .expect("scratch worktree");
    }
    let workspace = Workspace {
        kind: WorkspaceKind::Scratch,
        path: scratch_path,
        branch: None,
        name: Some(SCRATCH_NAME.to_string()),
    };
    let mut record = sample_record();
    record.id = id.to_string();
    record.project_id = project_id.to_string();
    record.cwd = workspace.path.to_string_lossy().to_string();
    record.workspace = Some(workspace.clone());
    manager.save(&record);
    lock(&manager.index).insert(id.to_string(), Arc::new(record));
    workspace
}

fn archive(manager: &SessionManager, id: &str) {
    manager
        .patch(id, &json!({ "archived": true }))
        .expect("known session");
}

#[test]
fn it_archiving_a_session_keeps_a_scratch_workspace_another_session_still_uses() {
    let (_workspace, manager, project_id, runner) = held_manager("gw-archive-shared");
    let workspace = scratch_session(&manager, &runner.git, &project_id, "sess-a");
    scratch_session(&manager, &runner.git, &project_id, "sess-b");

    archive(&manager, "sess-a");

    assert!(workspace.path.exists(), "the shared scratch must be kept");
}

#[test]
fn it_archiving_the_only_session_of_a_scratch_workspace_releases_it() {
    let (_workspace, manager, project_id, runner) = held_manager("gw-archive-sole");
    let workspace = scratch_session(&manager, &runner.git, &project_id, "sess-a");

    archive(&manager, "sess-a");

    assert!(
        !workspace.path.exists(),
        "the sole owner's scratch must be released"
    );
}

const HELD_WORKSPACE_KEY: &str = "held-workspace";
const HELD_STAGE_NAME: &str = "implement";
const HELD_STAGE_PREFIX: &str = "workflow stage";

/// A workspace held for a named stage reports that stage in its holder message.
#[test]
fn workspace_holder_names_the_holding_stage() {
    let workspace = TempWorkspace::new("holder_stage");
    let state_dir = workspace.child("state");
    std::fs::create_dir_all(&state_dir).unwrap();
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );

    assert!(manager.try_hold_workspace_for_stage(HELD_WORKSPACE_KEY, HELD_STAGE_NAME));
    let holder = manager.workspace_holder(HELD_WORKSPACE_KEY).unwrap();
    assert_eq!(holder, format!("{HELD_STAGE_PREFIX} {HELD_STAGE_NAME}"));
    assert!(holder.contains(HELD_STAGE_NAME));
}

/// Every permission mode a native stage session can ask for passes the launch validation.
#[test]
fn validate_permission_mode_accepts_every_stage_permission_mode() {
    for mode in PermissionMode::ALL {
        assert!(
            validate_permission_mode(mode.as_wire_str()).is_ok(),
            "{}",
            mode.as_wire_str()
        );
    }
}

/// A headless launch asking no mode or `default` runs `dontAsk`; another mode is kept.
#[test]
fn headless_launches_never_run_the_default_mode() {
    let dont_ask = PermissionMode::DontAsk;
    let default_mode = PermissionMode::Default.as_wire_str();
    assert_eq!(launch_permission_mode(None, true).unwrap(), dont_ask);
    assert_eq!(launch_permission_mode(Some(""), true).unwrap(), dont_ask);
    assert_eq!(
        launch_permission_mode(Some(default_mode), true).unwrap(),
        dont_ask
    );
    for kept in PermissionMode::ALL
        .into_iter()
        .filter(|mode| *mode != PermissionMode::Default)
    {
        assert_eq!(
            launch_permission_mode(Some(kept.as_wire_str()), true).unwrap(),
            kept
        );
    }
    assert_eq!(
        launch_permission_mode(None, false).unwrap(),
        PermissionMode::Default
    );
    assert_eq!(
        launch_permission_mode(Some(default_mode), false).unwrap(),
        PermissionMode::Default
    );
}

/// A mode that is not one of the known strings is refused, never replaced by `default`.
#[test]
fn launch_permission_mode_refuses_an_unknown_mode() {
    for headless in [false, true] {
        let error = launch_permission_mode(Some("bogus"), headless).unwrap_err();
        assert_eq!(
            error.to_string(),
            validate_permission_mode("bogus").unwrap_err().to_string()
        );
    }
}

/// A manager with one project, a registered test checkout and an unrelated directory.
fn checkout_roots_fixture(
    label: &str,
) -> (
    TempWorkspace,
    Arc<SessionManager>,
    crate::projects::Project,
    PathBuf,
    PathBuf,
) {
    let workspace = TempWorkspace::new(label);
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    let checkout_dir = workspace.path().join("checkout");
    let unrelated_dir = workspace.path().join("unrelated");
    for dir in [&state_dir, &project_dir, &checkout_dir, &unrelated_dir] {
        ensure_dir(dir);
    }
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let added = projects.add(project_dir.to_str().unwrap());
    let project = projects
        .set_test_checkout(&added.id, checkout_dir.to_str())
        .expect("absolute checkout")
        .expect("known project");
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );
    (workspace, manager, project, checkout_dir, unrelated_dir)
}

fn path_workspace(path: &Path) -> WorkspaceRequest {
    WorkspaceRequest {
        kind: WorkspaceKind::Path,
        ticket: None,
        name: None,
        path: Some(path.to_string_lossy().into_owned()),
    }
}

#[test]
fn an_explicit_workspace_on_a_project_test_checkout_is_accepted() {
    let (_workspace, manager, project, checkout, _) = checkout_roots_fixture("gw-checkout-ok");
    let resolved = manager
        .resolve_requested_workspace(&path_workspace(&checkout), &project)
        .expect("test checkout is accepted");
    assert_eq!(
        resolved.workspace.path,
        aidp_util::paths::plain_path(&checkout.canonicalize().expect("canonical checkout"))
    );
}

#[test]
fn an_explicit_workspace_on_an_unrelated_path_is_accepted() {
    let (_workspace, manager, project, _, unrelated) = checkout_roots_fixture("gw-checkout-no");
    let resolved = manager
        .resolve_requested_workspace(&path_workspace(&unrelated), &project)
        .expect("any existing directory is accepted");
    assert_eq!(
        resolved.workspace.path,
        aidp_util::paths::plain_path(&unrelated.canonicalize().expect("canonical dir"))
    );
}

#[test]
fn startup_keeps_no_final_session_in_memory_orphans_the_running_and_fails_a_queued_one_without_a_row(
) {
    let ws = TempWorkspace::new("gateway-session-startup");
    let state_dir = ws.path().join("state");
    let sessions_dir = state_dir.join("sessions");
    ensure_dir(&sessions_dir);
    for (id, status, title) in [
        ("past-a", SessionStatus::Done, "alpha"),
        ("past-b", SessionStatus::Failed, "beta"),
        ("was-running", SessionStatus::Running, "gamma"),
        ("waiting", SessionStatus::Queued, "delta"),
    ] {
        let mut rec = sample_record();
        rec.id = id.to_string();
        rec.status = status;
        rec.title = Some(title.to_string());
        write_json(&sessions_dir.join(format!("{id}.json")), &rec).unwrap();
    }
    let before = std::fs::read(sessions_dir.join("was-running.json")).unwrap();
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let mgr = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );

    let resident: Vec<String> = lock(&mgr.index).keys().cloned().collect();
    assert!(resident.is_empty());
    assert_eq!(mgr.total(), 4);
    assert_eq!(mgr.get("waiting").unwrap().status, SessionStatus::Failed);
    assert_eq!(mgr.get("past-a").unwrap().status, SessionStatus::Done);
    assert_eq!(
        mgr.get("was-running").unwrap().status,
        SessionStatus::Orphaned
    );
    assert_eq!(mgr.list(Some(SessionStatus::Done), None, 0).len(), 1);
    let found = mgr.search(None, None, Some("BET"), 10);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "past-b");
    assert_eq!(
        std::fs::read(sessions_dir.join("was-running.json")).unwrap(),
        before
    );
    assert!(lock(&mgr.index).is_empty(), "reads never fill the index");
}

#[test]
fn loading_fails_when_the_state_database_cannot_be_opened() {
    let workspace = TempWorkspace::new("gateway-load-no-database");
    let state_dir = workspace.child("state");
    std::fs::create_dir_all(aidp_state::paths::db_path(&state_dir)).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let error = SessionManager::try_load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    )
    .err()
    .expect("a state database that cannot be opened must stop the load");
    let text = format!("{error:#}");
    assert!(text.contains("state.db"), "{text}");
    assert!(text.contains("cannot be opened"), "{text}");
}

const MANY_SESSIONS: usize = 1100;
const MANY_TICKETS: usize = 40;
const FLOW_ORIGIN: &str = "flow";

fn seed_many(manager: &SessionManager) {
    for index in 0..MANY_SESSIONS {
        let mut record = sample_record();
        record.id = format!("many-{index:05}");
        record.started_at = format!(
            "2026-10-{:02}T{:02}:{:02}:00.000Z",
            1 + index / 1440 % 28,
            index / 60 % 24,
            index % 60
        );
        record.origin = Origin {
            kind: FLOW_ORIGIN.to_string(),
            r#ref: Some(format!("GH-{}", index % MANY_TICKETS)),
            label: None,
        };
        record.usage = Some(TokenTotals {
            input: 10,
            output: index as u64 % 7,
            cache_read: 100,
            cache_create: 1,
        });
        record.cost_usd = Some(0.5);
        crate::session_db::save(&manager.database, &record).unwrap();
    }
}

fn manager_in(workspace: &TempWorkspace) -> Arc<SessionManager> {
    let state_dir = workspace.child("state");
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    SessionManager::load_with_runner(
        &state_dir,
        bus,
        projects,
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    )
}

#[test]
fn a_hermes_transcript_is_read_with_no_hermes_provider_configured() {
    let workspace = TempWorkspace::new("gateway-hermes-unconfigured");
    let hermes = workspace.child("hermes");
    let live = hermes.join("cache/delegation/live");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(hermes.join("config.yaml"), "{}\n").unwrap();
    std::fs::write(live.join("task-0.log"), "child work").unwrap();
    std::env::set_var(aidp_util::env::HERMES_HOME_ENV, &hermes);
    let manager = manager_in(&workspace).with_providers_config(ProvidersConfig::default());

    let text = manager.subagent_transcript(&live.join("task-0.log").to_string_lossy());

    assert_eq!(text.as_deref(), Some("child work"));
}

#[test]
fn the_paged_read_matches_the_full_read_one_page_at_a_time() {
    let workspace = TempWorkspace::new("gateway-paged-sessions");
    let manager = manager_in(&workspace);
    seed_many(&manager);
    let query = SessionQuery {
        with_ticket: true,
        ..SessionQuery::default()
    };
    let full: Vec<String> = manager.query(&query).into_iter().map(|r| r.id).collect();
    let (reads_before, _) = manager.database.io_counts();
    let paged: Vec<String> = manager
        .stream(query.clone())
        .into_iter()
        .map(|r| r.id)
        .collect();
    let (reads_after, _) = manager.database.io_counts();
    assert_eq!(paged.len(), MANY_SESSIONS);
    assert_eq!(paged, full);
    let pages = MANY_SESSIONS
        .div_ceil(aidp_gateway_base::models::constants::session_sql::SESSION_PAGE_SIZE);
    assert_eq!((reads_after - reads_before) as usize, pages);
    let limited = SessionQuery {
        limit: Some(300),
        ..query
    };
    assert_eq!(manager.stream(limited).into_iter().count(), 300);
}

#[test]
fn the_cost_reports_of_many_sessions_equal_those_of_the_full_list() {
    let workspace = TempWorkspace::new("gateway-streamed-reports");
    let manager = manager_in(&workspace);
    seed_many(&manager);
    let vault = workspace.child("vault");
    let range = SessionQuery {
        from: Some("2026-10-01T00:00:00.000Z".to_string()),
        ..SessionQuery::default()
    };
    let all = manager.query(&range);
    let streamed = manager.stream(range);
    assert_eq!(all.len(), MANY_SESSIONS);

    let expected = crate::usage::aggregate(&all, None, None, "day").unwrap();
    let actual = crate::usage::aggregate(&streamed, None, None, "day").unwrap();
    assert_eq!(json!(actual), json!(expected));

    let expected = crate::cost_routes::anomaly_report(&all, None, None);
    let actual = crate::cost_routes::anomaly_report(&streamed, None, None);
    assert_eq!(json!(actual), json!(expected));
    assert_eq!(actual.n, MANY_TICKETS);

    let expected = crate::cost_routes::usage_report(&all, None, None, "ticket", Some(&vault));
    let actual = crate::cost_routes::usage_report(&streamed, None, None, "ticket", Some(&vault));
    assert_eq!(json!(actual), json!(expected));
    assert_eq!(actual.totals.sessions as usize, MANY_SESSIONS);

    let expected = crate::cost_routes::ticket_costs_report(&all, Some(&vault), None);
    let actual = crate::cost_routes::ticket_costs_report(&streamed, Some(&vault), None);
    assert_eq!(json!(actual), json!(expected));
    assert_eq!(actual.len(), MANY_TICKETS);
}

fn running_session_with_events(
    workspace: &TempWorkspace,
    count: usize,
) -> (Arc<SessionManager>, Arc<Live>, String) {
    let manager = manager_in(workspace);
    let id = "live-1".to_string();
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            manager.events_file(&id),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    let mut record = sample_record();
    record.id = id.clone();
    record.status = SessionStatus::Running;
    record.event_count = 0;
    lock(&manager.index).insert(id.clone(), Arc::new(record));
    lock(&manager.live).insert(id.clone(), live.clone());
    for index in 0..count {
        manager.push_event(&id, &live, json!({ "type": "n", "n": index }));
    }
    (manager, live, id)
}

fn drain(
    manager: &SessionManager,
    id: &str,
    cursor: &mut aidp_gateway_base::models::event_cursor::EventCursor,
) -> Vec<u64> {
    let mut seen = Vec::new();
    loop {
        let page = manager.events_page(
            id,
            cursor,
            aidp_gateway_base::models::constants::session_events::EVENTS_PAGE_SIZE,
        );
        if page.is_empty() {
            return seen;
        }
        seen.extend(page.iter().filter_map(|event| event["n"].as_u64()));
    }
}

#[test]
fn a_running_session_keeps_a_bounded_window_and_a_reader_still_sees_every_event() {
    use aidp_gateway_base::models::constants::session_events::MAX_LIVE_EVENTS;
    let workspace = TempWorkspace::new("gateway-live-window");
    let total = MAX_LIVE_EVENTS * 2 + 37;
    let (manager, live, id) = running_session_with_events(&workspace, total);
    assert_eq!(lock(&live.events).len(), MAX_LIVE_EVENTS);
    assert_eq!(lock(&live.events).total(), total);
    assert_eq!(manager.get(&id).unwrap().event_count as usize, total);

    let mut cursor = aidp_gateway_base::models::event_cursor::EventCursor::default();
    let seen = drain(&manager, &id, &mut cursor);
    assert_eq!(seen, (0..total as u64).collect::<Vec<_>>());
    assert_eq!(cursor.index, total);

    manager.push_event(&id, &live, json!({ "type": "n", "n": total }));
    assert_eq!(drain(&manager, &id, &mut cursor), vec![total as u64]);
    assert!(manager.events(&id).len() <= total + 1);
}

#[test]
fn a_reader_that_fell_behind_the_window_resumes_from_the_log_without_gap_or_repeat() {
    use aidp_gateway_base::models::constants::session_events::{EVENTS_PAGE_SIZE, MAX_LIVE_EVENTS};
    let workspace = TempWorkspace::new("gateway-live-lagging-reader");
    let (manager, live, id) = running_session_with_events(&workspace, EVENTS_PAGE_SIZE);
    let mut cursor = aidp_gateway_base::models::event_cursor::EventCursor::default();
    let mut seen = drain(&manager, &id, &mut cursor);
    assert_eq!(seen.len(), EVENTS_PAGE_SIZE);
    for index in EVENTS_PAGE_SIZE..EVENTS_PAGE_SIZE + MAX_LIVE_EVENTS + 300 {
        manager.push_event(&id, &live, json!({ "type": "n", "n": index }));
    }
    assert!(lock(&live.events).first_index() > cursor.index);
    seen.extend(drain(&manager, &id, &mut cursor));
    let expected: Vec<u64> = (0..(EVENTS_PAGE_SIZE + MAX_LIVE_EVENTS + 300) as u64).collect();
    assert_eq!(seen, expected);
}

#[test]
fn a_finished_session_is_paged_from_its_log() {
    let workspace = TempWorkspace::new("gateway-finished-session-events");
    let (manager, _live, id) = running_session_with_events(&workspace, 450);
    manager.release_live(&id);
    let mut cursor = aidp_gateway_base::models::event_cursor::EventCursor::default();
    let seen = drain(&manager, &id, &mut cursor);
    assert_eq!(seen, (0..450u64).collect::<Vec<_>>());
    assert!(cursor.offset.is_some());
}

#[test]
fn a_stale_manager_cannot_move_an_orphaned_record_back_to_running() {
    let workspace = TempWorkspace::new("gateway-stale-writer");
    let stale = manager_in(&workspace);
    let mut record = sample_record();
    record.status = SessionStatus::Running;
    record.ended_at = None;
    crate::session_db::save(&stale.database, &record).unwrap();
    lock(&stale.index).insert(record.id.clone(), Arc::new(record.clone()));

    let restarted = manager_in(&workspace);
    assert_eq!(
        restarted.get(&record.id).unwrap().status,
        SessionStatus::Orphaned
    );

    stale.update(&record.id, |held| held.turns += 1);

    let stored = restarted.get(&record.id).unwrap();
    assert_eq!(stored.status, SessionStatus::Orphaned);
    assert!(stored.ended_at.is_some());
}

#[test]
fn a_large_legacy_session_directory_imports_in_batches_and_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let total = 130;
    for index in 0..total {
        let mut record = sample_record();
        record.id = format!("sess-{index:03}");
        write_json(&dir.path().join(format!("{}.json", record.id)), &record).unwrap();
    }
    std::fs::write(dir.path().join("broken.json"), "{ not json").unwrap();
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();

    let imported = crate::session_db::import_directory(&database, dir.path()).unwrap();
    assert_eq!(imported, Some(total));
    let stored: i64 = database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(stored, total as i64);
    let unreadable = crate::session_db::import_unreadable(&database)
        .unwrap()
        .unwrap();
    assert_eq!(unreadable.len(), 1);
    assert_eq!(
        crate::session_db::import_directory(&database, dir.path()).unwrap(),
        None
    );
}

#[test]
fn a_legacy_session_with_verbatim_paths_is_imported_with_plain_paths() {
    let dir = tempfile::tempdir().unwrap();
    let mut record = sample_record();
    record.cwd = VERBATIM_WORKTREE.to_string();
    record.workspace = Some(Workspace {
        kind: WorkspaceKind::Ticket,
        path: PathBuf::from(VERBATIM_WORKTREE),
        branch: None,
        name: None,
    });
    write_json(&dir.path().join("sess-1.json"), &record).unwrap();
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();

    crate::session_db::import_directory(&database, dir.path()).unwrap();

    let stored = crate::session_db::get(&database, &record.id).unwrap();
    assert_eq!(stored.cwd, PLAIN_WORKTREE);
    assert_eq!(
        stored.workspace.unwrap().path,
        PathBuf::from(PLAIN_WORKTREE)
    );
    let data: String = database
        .read(|connection| {
            Ok(connection.query_row("SELECT data FROM sessions", [], |row| row.get(0))?)
        })
        .unwrap();
    assert!(!data.contains(VERBATIM_MARKER_ESCAPED), "{data}");
}

#[test]
fn a_write_the_final_guard_drops_is_reported_and_the_final_record_stays() {
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    let mut finished = sample_record();
    finished.status = SessionStatus::Done;
    assert!(crate::session_db::save(&database, &finished).unwrap());

    let mut stale = finished.clone();
    stale.status = SessionStatus::Running;
    stale.ended_at = None;
    assert!(!crate::session_db::save(&database, &stale).unwrap());
    assert_eq!(
        crate::session_db::get(&database, &finished.id)
            .unwrap()
            .status,
        SessionStatus::Done
    );

    finished.turns += 1;
    assert!(crate::session_db::save(&database, &finished).unwrap());
}

fn session_directory(count: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for index in 0..count {
        let mut record = sample_record();
        record.id = format!("sess-{index:03}");
        write_json(&dir.path().join(format!("{}.json", record.id)), &record).unwrap();
    }
    dir
}

fn run_sql(database: &aidp_state::db::StateDb, sql: &'static str) {
    database
        .write(|transaction| Ok(transaction.execute_batch(sql)?))
        .unwrap();
}

#[test]
fn a_resumed_session_import_reports_every_record_it_brought_in() {
    let dir = session_directory(7);
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    let interrupted =
        crate::session_db::import_directory_in_batches(&database, dir.path(), 3, Some(2)).unwrap();
    assert_eq!(interrupted, None);
    let resumed =
        crate::session_db::import_directory_in_batches(&database, dir.path(), 3, None).unwrap();
    assert_eq!(resumed, Some(7));
}

#[test]
fn a_session_row_that_cannot_be_written_is_listed_and_skipped_and_the_batch_commits() {
    let dir = session_directory(3);
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    run_sql(
        &database,
        "CREATE TRIGGER refuse BEFORE INSERT ON sessions WHEN new.id = 'sess-001' BEGIN SELECT RAISE(ABORT, 'refused row'); END",
    );
    let imported = crate::session_db::import_directory(&database, dir.path()).unwrap();
    assert_eq!(imported, Some(2));
    let unreadable = crate::session_db::import_unreadable(&database)
        .unwrap()
        .unwrap();
    assert_eq!(unreadable.len(), 1);
    assert!(unreadable[0].ends_with("sess-001.json"));
    assert_eq!(
        crate::session_db::import_directory(&database, dir.path()).unwrap(),
        None
    );
}

#[test]
fn a_session_import_failing_three_times_the_same_way_is_given_up_until_a_retry() {
    let dir = session_directory(2);
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    run_sql(
        &database,
        "CREATE TRIGGER no_marker BEFORE INSERT ON meta WHEN new.key = 'sessions_imported' BEGIN SELECT RAISE(ABORT, 'no marker'); END",
    );
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        assert!(crate::session_db::import_directory(&database, dir.path()).is_err());
    }
    assert_eq!(
        aidp_state::import_state::failures(&database).unwrap().len(),
        1
    );
    assert_eq!(
        crate::session_db::import_directory(&database, dir.path()).unwrap(),
        None
    );
    run_sql(&database, "DROP TRIGGER no_marker");
    assert_eq!(
        aidp_state::import_state::clear_failures(&database).unwrap(),
        1
    );
    assert!(crate::session_db::import_directory(&database, dir.path())
        .unwrap()
        .is_some());
}

#[test]
fn prompt_and_inputs_live_in_cold_storage_and_leave_with_the_session() {
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    let mut record = sample_record();
    record.prompt = "launch prompt".to_string();
    record.inputs = Some(BTreeMap::from([("k".to_string(), "v".to_string())]));
    crate::session_db::save(&database, &record).unwrap();
    record.prompt = "ignored rewrite".to_string();
    record.turns += 1;
    crate::session_db::save(&database, &record).unwrap();
    let data: String = database
        .read(|connection| {
            Ok(connection.query_row("SELECT data FROM sessions", [], |row| row.get(0))?)
        })
        .unwrap();
    assert!(
        !data.contains("launch prompt") && !data.contains("\"inputs\""),
        "{data}"
    );
    let stored = crate::session_db::get(&database, &record.id).unwrap();
    assert_eq!(stored.prompt, "launch prompt");
    assert_eq!(stored.inputs, record.inputs);
    assert_eq!(stored.turns, record.turns);
    assert!(crate::session_db::delete(&database, &record.id).unwrap());
    let cold: i64 = database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM session_cold", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(cold, 0);
}

fn detail_session(
    manager: &SessionManager,
    id: &str,
    status: SessionStatus,
    ended_days_ago: i64,
    pinned: bool,
) {
    let mut record = sample_record();
    record.id = id.to_string();
    record.status = status;
    record.pinned = pinned;
    let ended = chrono::Utc::now() - chrono::Duration::days(ended_days_ago);
    record.started_at = aidp_util::time::iso_millis(ended);
    record.ended_at = status
        .is_final()
        .then(|| aidp_util::time::iso_millis(ended));
    crate::session_db::save(&manager.database, &record).unwrap();
    std::fs::write(manager.events_file(id), "{}\n").unwrap();
}

#[test]
fn sessions_of_a_status_are_counted_from_the_database() {
    let workspace = TempWorkspace::new("session-count-status");
    let manager = manager_in(&workspace);
    detail_session(&manager, "lost-a", SessionStatus::Orphaned, 1, false);
    detail_session(&manager, "lost-b", SessionStatus::Orphaned, 1, false);
    detail_session(&manager, "finished", SessionStatus::Done, 1, false);

    assert_eq!(manager.count_status(SessionStatus::Orphaned), 2);
    assert_eq!(manager.count_status(SessionStatus::Failed), 0);
}

#[test]
fn old_final_sessions_lose_their_detail_but_stay_listed() {
    let workspace = TempWorkspace::new("session-retention");
    let manager = SessionManager::load_with_runner(
        &workspace.child("state"),
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&workspace.child("state"))),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    let old = i64::from(
        aidp_core::settings::current()
            .gateway
            .detail_retention_days(),
    ) + 1;
    detail_session(&manager, "old", SessionStatus::Done, old, false);
    detail_session(&manager, "recent", SessionStatus::Done, 1, false);
    detail_session(&manager, "live", SessionStatus::Running, old, false);
    detail_session(&manager, "pinned", SessionStatus::Done, old, true);
    manager.purge_old_details();
    let purged = crate::session_db::get(&manager.database, "old").unwrap();
    assert!(purged.prompt.is_empty() && purged.inputs.is_none());
    assert!(!manager.events_file("old").exists());
    assert_eq!(manager.query(&SessionQuery::default()).len(), 4);
    for kept in ["recent", "live", "pinned"] {
        let record = crate::session_db::get(&manager.database, kept).unwrap();
        assert!(!record.prompt.is_empty(), "{kept}");
        assert!(manager.events_file(kept).exists(), "{kept}");
    }
}

#[test]
fn a_zero_retention_purges_nothing_and_a_longer_one_spares_younger_sessions() {
    let workspace = TempWorkspace::new("session-retention-setting");
    let manager = SessionManager::load_with_runner(
        &workspace.child("state"),
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&workspace.child("state"))),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    detail_session(&manager, "old", SessionStatus::Done, 400, false);
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.gateway.detail_retention_days = 0;
    aidp_core::settings::install(settings.clone());
    manager.purge_old_details();
    assert!(!crate::session_db::get(&manager.database, "old")
        .unwrap()
        .prompt
        .is_empty());
    settings.gateway.detail_retention_days = 500;
    aidp_core::settings::install(settings.clone());
    manager.purge_old_details();
    assert!(!crate::session_db::get(&manager.database, "old")
        .unwrap()
        .prompt
        .is_empty());
    settings.gateway.detail_retention_days = 399;
    aidp_core::settings::install(settings);
    manager.purge_old_details();
    assert!(crate::session_db::get(&manager.database, "old")
        .unwrap()
        .prompt
        .is_empty());
}

const PINNED_SESSIONS: usize = SESSION_PURGE_BATCH + 5;
const PURGE_PLAN: &str = "EXPLAIN QUERY PLAN ";
const PURGE_INDEX: &str = "sessions_purgeable";

#[test]
fn pinned_sessions_never_starve_the_purge_and_a_purged_one_is_not_selected_again() {
    let workspace = TempWorkspace::new("session-purge-pinned");
    let manager = SessionManager::load_with_runner(
        &workspace.child("state"),
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&workspace.child("state"))),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    let old = i64::from(
        aidp_core::settings::current()
            .gateway
            .detail_retention_days(),
    ) + 5;
    for index in 0..PINNED_SESSIONS {
        detail_session(
            &manager,
            &format!("pin-{index}"),
            SessionStatus::Done,
            old,
            true,
        );
    }
    detail_session(&manager, "plain", SessionStatus::Done, old - 1, false);
    manager.purge_old_details();
    assert!(crate::session_db::get(&manager.database, "plain")
        .unwrap()
        .prompt
        .is_empty());
    let cutoff = "9999";
    let again =
        crate::session_db::purge_details(&manager.database, cutoff, SESSION_PURGE_BATCH).unwrap();
    assert!(again.is_empty());
    let plan: String = manager
        .database
        .read(|connection| {
            let mut statement =
                connection.prepare(&format!("{PURGE_PLAN}{SELECT_PURGEABLE_SESSIONS}"))?;
            let rows = statement
                .query_map(rusqlite::params![cutoff, 1], |row| row.get::<_, String>(3))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows.join(" "))
        })
        .unwrap();
    assert!(plan.contains(PURGE_INDEX), "{plan}");
}

#[test]
fn the_list_carries_no_cold_detail_and_the_detail_read_does() {
    let workspace = TempWorkspace::new("session-list-cold");
    let manager = SessionManager::load_with_runner(
        &workspace.child("state"),
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&workspace.child("state"))),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    detail_session(&manager, "one", SessionStatus::Done, 1, false);
    let listed = manager.search(None, None, None, 10);
    assert_eq!(listed.len(), 1);
    assert!(listed[0].prompt.is_empty() && listed[0].inputs.is_none());
    let detail = manager.get("one").unwrap();
    assert!(!detail.prompt.is_empty());
}

const QUEUE_WAIT: Duration = Duration::from_secs(10);
const QUEUE_FILE_NAME: &str = "queue.json";
const QUEUE_IMPORTED_NAME: &str = "queue.json.imported";
const JOURNAL_LAUNCH: &str = "launch";
const JOURNAL_STARTED: &str = "started";
const DEQUEUED_CANCELLED: &str = "cancelled";

fn queue_rows(manager: &SessionManager) -> usize {
    crate::session_db::queued_launches(&manager.database)
        .unwrap()
        .len()
}

fn dequeued_events(manager: &SessionManager) -> Vec<Value> {
    manager
        .bus
        .recent(1000, 0)
        .into_iter()
        .filter(|event| event["type"] == SESSION_DEQUEUED_EVENT)
        .map(|event| event["data"].clone())
        .collect()
}

fn queue_behind_a_running_session(
    label: &str,
) -> (TempWorkspace, Arc<SessionManager>, String, String) {
    let (workspace, manager, project_id, _runner) = held_manager(label);
    let Launch::Started(running) = manager
        .start(prompt_request(&project_id, None))
        .expect("first")
    else {
        panic!("the first launch must start");
    };
    let Launch::Queued(queued) = manager
        .start(prompt_request(&project_id, None))
        .expect("second")
    else {
        panic!("the second launch must queue");
    };
    (workspace, manager, running.id.clone(), queued.id.clone())
}

#[test]
fn a_refused_launch_is_a_queued_session_with_the_queue_entry_id() {
    let (_workspace, manager, running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-id");
    let record = manager
        .get(&queued_id)
        .expect("the queue id is a session id");
    assert_eq!(record.status, SessionStatus::Queued);
    assert_eq!(manager.queue_list(None)[0]["id"], queued_id.as_str());
    assert_eq!(queue_rows(&manager), 1);
    let listed = manager.list(Some(SessionStatus::Queued), None, 10);
    assert_eq!(
        listed.iter().map(|rec| rec.id.as_str()).collect::<Vec<_>>(),
        [queued_id.as_str()]
    );
    assert_eq!(manager.live().len(), 1);
    assert_eq!(manager.live()[0].id, running_id);
    assert_eq!(manager.running_count(), 1);
    assert!(manager.reply(&queued_id, &json!({ "text": "hi" })).is_err());
    assert!(manager.interrupt(&queued_id).is_err());
}

#[test]
fn the_dequeued_launch_starts_the_queued_session_itself() {
    let (_workspace, manager, running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-start");
    manager.cancel(&running_id).expect("cancel");
    wait_until("the queued session to run", QUEUE_WAIT, || {
        manager
            .get(&queued_id)
            .is_some_and(|rec| rec.status == SessionStatus::Running)
    });
    let journal = crate::session_db::transitions_of(&manager.database, &queued_id);
    assert_eq!(
        journal,
        vec![
            (None, JOURNAL_LAUNCH, SessionStatus::Starting),
            (
                Some(SessionStatus::Starting),
                JOURNAL_STARTED,
                SessionStatus::Running
            )
        ]
    );
    assert_eq!(queue_rows(&manager), 0);
    assert_eq!(manager.queue_depth(), 0);
    wait_until("the dequeued event", QUEUE_WAIT, || {
        !dequeued_events(&manager).is_empty()
    });
    let events = dequeued_events(&manager);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["queueId"], queued_id.as_str());
    assert_eq!(events[0]["sessionId"], queued_id.as_str());
    assert_eq!(events[0]["reason"], DequeueReason::Started.as_str());
    manager.cancel(&queued_id).ok();
}

#[test]
fn a_launch_that_fails_ends_its_session_failed() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-queued-failed");
    let project = manager.projects.get(&project_id).expect("project");
    let entry = enqueue_session(
        &manager,
        QueuedLaunch {
            id: "queued-broken".to_string(),
            project_id: project_id.clone(),
            project_name: project.name,
            template_id: None,
            target: None,
            engine: ENGINE_PROMPT.to_string(),
            priority: 0,
            status: SessionStatus::Queued.as_str().to_string(),
            queued_at: now_iso(),
            origin: Origin::new("api"),
            workspace_key: None,
            reason: None,
            request: json!({ "projectId": 7 }),
        },
    );
    manager.drain_queue();
    let record = manager.get(&entry.id).expect("the session stays");
    assert_eq!(record.status, SessionStatus::Failed);
    assert!(record.last_text.is_some_and(|text| !text.is_empty()));
    assert_eq!(queue_rows(&manager), 0);
    let events = dequeued_events(&manager);
    assert_eq!(events[0]["reason"], DequeueReason::Failed.as_str());
    assert_eq!(events[0]["queueId"], entry.id.as_str());
    assert!(events[0]["error"].is_string());
}

#[test]
fn cancelling_a_queued_session_deletes_every_row() {
    let (_workspace, manager, _running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-cancel");
    manager.cancel(&queued_id).expect("cancel");
    assert!(manager.get(&queued_id).is_none());
    assert!(!crate::session_db::exists(&manager.database, &queued_id).unwrap());
    assert_eq!(queue_rows(&manager), 0);
    assert_eq!(manager.queue_depth(), 0);
    assert!(crate::session_db::transitions_of(&manager.database, &queued_id).is_empty());
    let cold: i64 = manager
        .database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM session_cold", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(cold, 1, "only the running session keeps a cold row");
    let events = dequeued_events(&manager);
    assert_eq!(events[0]["reason"], DEQUEUED_CANCELLED);
    assert_eq!(events[0]["queueId"], queued_id.as_str());
}

#[test]
fn a_restart_keeps_queued_sessions_queued_and_still_drains_them() {
    let (workspace, manager, running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-restart");
    manager.shutdown();
    drop(manager);
    let state_dir = workspace.path().join("state");
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let restarted = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(HeldRunner::default()),
    );
    assert_eq!(
        restarted.get(&running_id).unwrap().status,
        SessionStatus::Orphaned
    );
    assert_eq!(
        restarted.get(&queued_id).unwrap().status,
        SessionStatus::Queued
    );
    assert_eq!(restarted.queue_depth(), 1);
    restarted.drain_queue();
    assert_eq!(
        restarted.get(&queued_id).unwrap().status,
        SessionStatus::Running
    );
    assert_eq!(restarted.queue_depth(), 0);
    restarted.cancel(&queued_id).ok();
}

fn legacy_entry(
    id: &str,
    project: &crate::projects::Project,
    priority: i32,
    queued_at: &str,
) -> QueuedLaunch {
    QueuedLaunch {
        id: id.to_string(),
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        template_id: None,
        target: None,
        engine: ENGINE_PROMPT.to_string(),
        priority,
        status: SessionStatus::Queued.as_str().to_string(),
        queued_at: queued_at.to_string(),
        origin: Origin::new("api"),
        workspace_key: None,
        reason: None,
        request: serde_json::to_value(prompt_request(&project.id, None)).unwrap(),
    }
}

fn manager_with_queue_file(
    label: &str,
    content: Option<&dyn Fn(&crate::projects::Project) -> String>,
) -> (TempWorkspace, Arc<SessionManager>, crate::projects::Project) {
    let workspace = TempWorkspace::new(label);
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    ensure_dir(&state_dir);
    ensure_dir(&project_dir);
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    if let Some(content) = content {
        std::fs::write(state_dir.join(QUEUE_FILE_NAME), content(&project)).unwrap();
    }
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(HeldRunner::default()),
    );
    (workspace, manager, project)
}

#[test]
fn queue_json_is_imported_once_as_queued_sessions() {
    let entries = |project: &crate::projects::Project| {
        serde_json::to_string_pretty(&[
            legacy_entry("legacy-a", project, 0, "2026-01-01T00:00:00.000Z"),
            legacy_entry("legacy-b", project, 4, "2026-01-02T00:00:00.000Z"),
        ])
        .unwrap()
    };
    let (workspace, manager, project) = manager_with_queue_file("gw-queue-import", Some(&entries));
    let state_dir = workspace.path().join("state");
    assert!(!state_dir.join(QUEUE_FILE_NAME).exists());
    assert!(state_dir.join(QUEUE_IMPORTED_NAME).exists());
    let listed = manager.queue_list(Some(&project.id));
    assert_eq!(listed[0]["id"], "legacy-b");
    assert_eq!(listed[0]["priority"], 4);
    assert_eq!(listed[1]["id"], "legacy-a");
    assert_eq!(listed[1]["queuedAt"], "2026-01-01T00:00:00.000Z");
    for id in ["legacy-a", "legacy-b"] {
        assert_eq!(manager.get(id).unwrap().status, SessionStatus::Queued);
    }
    assert_eq!(queue_rows(&manager), 2);
}

#[test]
fn a_corrupt_queue_json_is_reported_left_in_place_and_imports_nothing() {
    let corrupt = |_: &crate::projects::Project| "[{ \"id\": \"broken".to_string();
    let (workspace, manager, _project) =
        manager_with_queue_file("gw-queue-corrupt", Some(&corrupt));
    let state_dir = workspace.path().join("state");
    assert_eq!(
        std::fs::read_to_string(state_dir.join(QUEUE_FILE_NAME)).unwrap(),
        corrupt(&_project)
    );
    assert!(!state_dir.join(QUEUE_IMPORTED_NAME).exists());
    assert_eq!(manager.queue_depth(), 0);
    assert_eq!(manager.total(), 0);
    let files: Vec<String> = crate::queue::document_error(&state_dir)
        .into_iter()
        .map(|document| document.file)
        .collect();
    assert_eq!(files, vec![QUEUE_FILE_NAME.to_string()]);
}

#[test]
fn a_session_ending_while_a_launch_is_being_queued_still_drains_it() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-queued-gate");
    let Launch::Started(running) = manager
        .start(prompt_request(&project_id, None))
        .expect("first")
    else {
        panic!("the first launch must start");
    };
    let project = manager.projects.get(&project_id).expect("project");
    let gate = lock(&manager.admission);
    let canceller = {
        let manager = manager.clone();
        let id = running.id.clone();
        thread::spawn(move || manager.cancel(&id))
    };
    wait_until("the running session to end", QUEUE_WAIT, || {
        !manager.is_running(&running.id)
    });
    let entry = enqueue_session(
        &manager,
        legacy_entry("queued-late", &project, 0, &now_iso()),
    );
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Queued
    );
    drop(gate);
    canceller.join().unwrap().expect("cancel");
    wait_until("the late launch to run", QUEUE_WAIT, || {
        manager
            .get(&entry.id)
            .is_some_and(|rec| rec.status == SessionStatus::Running)
    });
    manager.cancel(&entry.id).ok();
}

const JOURNAL_BLOCKED: &str = "blocked";

fn block_journal(manager: &SessionManager, event: SessionEvent) {
    let sql = format!(
        "CREATE TRIGGER block_event BEFORE INSERT ON transitions WHEN NEW.event = {} \
         BEGIN SELECT RAISE(ABORT, '{JOURNAL_BLOCKED}'); END",
        event.code()
    );
    manager
        .database
        .write(|transaction| Ok(transaction.execute_batch(&sql)?))
        .unwrap();
}

fn spawned(runner: &HeldRunner) -> usize {
    lock(&runner.stdin_logs).len()
}

fn request_of(entry: &QueuedLaunch) -> StartRequest {
    serde_json::from_value(entry.request.clone()).unwrap()
}

/// A manager whose queued launch was claimed (off the list, still `queued`) while its blocker ended.
fn claimed_launch(
    label: &str,
) -> (
    TempWorkspace,
    Arc<SessionManager>,
    Arc<HeldRunner>,
    QueuedLaunch,
) {
    let (workspace, manager, project_id, runner) = held_manager(label);
    let Launch::Started(running) = manager
        .start(prompt_request(&project_id, None))
        .expect("first")
    else {
        panic!("the first launch must start");
    };
    let Launch::Queued(queued) = manager
        .start(prompt_request(&project_id, None))
        .expect("second")
    else {
        panic!("the second launch must queue");
    };
    let entry = manager.queue.take(&queued.id).expect("claimed");
    manager.cancel(&running.id).expect("cancel");
    wait_until("the blocker to end", QUEUE_WAIT, || {
        !manager.is_running(&running.id)
    });
    (workspace, manager, runner, entry)
}

#[test]
fn a_launch_whose_journal_write_fails_never_spawns_the_agent() {
    let (_workspace, manager, runner, entry) = claimed_launch("gw-claim-launch-write");
    block_journal(&manager, SessionEvent::Launch);
    let outcome = manager.launch(entry.id.clone(), request_of(&entry), Some(entry.clone()));
    assert!(outcome.is_err());
    assert_eq!(spawned(&runner), 1, "only the blocker was ever spawned");
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Queued
    );
    assert_eq!(queue_rows(&manager), 1);
    assert!(manager.live().is_empty());
}

#[test]
fn a_started_write_that_fails_kills_the_spawned_agent() {
    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-started-write");
    block_journal(&manager, SessionEvent::Started);
    let outcome = manager.launch(entry.id.clone(), request_of(&entry), Some(entry.clone()));
    assert!(outcome.is_err());
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Failed
    );
    assert!(manager.live().is_empty());
}

#[test]
fn a_failed_transition_write_changes_nothing_in_memory() {
    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-no-change");
    block_journal(&manager, SessionEvent::Launch);
    let moved = manager.transition(&entry.id, SessionEvent::Launch, |_| {});
    assert_eq!(moved, Some(Err(SessionReject::NotSaved)));
    assert_eq!(
        manager.snapshot(&entry.id).unwrap().status,
        SessionStatus::Queued
    );
}

#[test]
fn cancelling_a_claimed_queued_session_is_not_lost() {
    let (_workspace, manager, runner, entry) = claimed_launch("gw-claim-cancel");
    manager.cancel(&entry.id).expect("cancel");
    assert!(manager.get(&entry.id).is_none());
    assert_eq!(queue_rows(&manager), 0);
    let outcome = manager.launch(entry.id.clone(), request_of(&entry), Some(entry.clone()));
    let error = outcome.err().unwrap();
    assert_eq!(error.to_string(), QUEUED_SESSION_GONE);
    assert!(matches!(
        error
            .downcast_ref::<aidp_util::carried_error::CarriedError>()
            .and_then(|carried| carried.downcast_ref()),
        Some(crate::models::enums::session_error::SessionError::QueuedSessionGone)
    ));
    assert_eq!(spawned(&runner), 1);
    assert_eq!(dequeued_events(&manager)[0]["reason"], DEQUEUED_CANCELLED);
}

#[test]
fn cancelling_a_starting_session_without_an_agent_ends_it_cancelled() {
    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-starting");
    assert!(matches!(
        manager.transition(&entry.id, SessionEvent::Launch, |_| {}),
        Some(Ok(_))
    ));
    manager.cancel(&entry.id).expect("cancel");
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Cancelled
    );
}

#[test]
fn a_starting_session_is_not_deleted_but_a_claimed_queued_one_is() {
    let (_workspace, manager, runner, entry) = claimed_launch("gw-claim-delete");
    assert!(manager.delete(&entry.id).unwrap());
    assert!(manager.get(&entry.id).is_none());
    let outcome = manager.launch(entry.id.clone(), request_of(&entry), Some(entry.clone()));
    assert_eq!(outcome.err().unwrap().to_string(), QUEUED_SESSION_GONE);
    assert_eq!(spawned(&runner), 1);

    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-delete-starting");
    manager.transition(&entry.id, SessionEvent::Launch, |_| {});
    assert!(!manager.delete(&entry.id).unwrap());
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Starting
    );
}

#[test]
fn a_shutdown_after_the_launch_move_fails_the_session_and_lists_nothing() {
    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-shutdown");
    manager.transition(&entry.id, SessionEvent::Launch, |_| {});
    manager.shutting_down.store(true, Ordering::SeqCst);
    assert!(manager.replay_queued(entry.clone()));
    assert_eq!(manager.queue_depth(), 0);
    assert_eq!(
        manager.get(&entry.id).unwrap().status,
        SessionStatus::Failed
    );
}

#[test]
fn a_shutdown_with_a_deleted_session_requeues_nothing() {
    let (_workspace, manager, _runner, entry) = claimed_launch("gw-claim-shutdown-gone");
    assert!(manager.delete(&entry.id).unwrap());
    manager.shutting_down.store(true, Ordering::SeqCst);
    manager.replay_queued(entry);
    assert_eq!(manager.queue_depth(), 0);
}

#[test]
fn a_cancel_between_listing_and_indexing_leaves_no_zombie() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-claim-zombie");
    let project = manager.projects.get(&project_id).expect("project");
    let entry = legacy_entry("zombie", &project, 0, &now_iso());
    let mut record = sample_record();
    record.id = entry.id.clone();
    record.project_id = project_id;
    record.status = SessionStatus::Queued;
    let gate = lock(&manager.admission);
    manager
        .queue
        .enqueue(entry.clone(), &record)
        .expect("listed");
    let (signal, signalled) = std::sync::mpsc::channel();
    let canceller = {
        let (manager, id) = (manager.clone(), entry.id.clone());
        thread::spawn(move || {
            signal.send(()).unwrap();
            manager.queue_cancel(&id)
        })
    };
    signalled.recv().unwrap();
    thread::sleep(Duration::from_millis(100));
    lock(&manager.index).insert(entry.id.clone(), Arc::new(record));
    drop(gate);
    assert!(canceller.join().unwrap().unwrap().is_some());
    assert!(manager.get(&entry.id).is_none());
    assert_eq!(queue_rows(&manager), 0);
    assert_eq!(manager.queue_depth(), 0);
}

#[test]
fn a_failed_database_delete_keeps_the_queued_launch_waiting() {
    let (_workspace, manager, _running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-cancel-fails");
    manager
        .database
        .write(|transaction| {
            Ok(transaction.execute_batch(
                "CREATE TRIGGER refuse_delete BEFORE DELETE ON sessions BEGIN SELECT RAISE(ABORT, 'refused'); END",
            )?)
        })
        .unwrap();
    assert!(manager.queue_cancel(&queued_id).is_err());
    let error = manager.withdraw_queued(&queued_id).unwrap_err();
    assert!(error.to_string().contains("may still start"), "{error}");
    assert!(!manager.delete(&queued_id).unwrap());
    assert_eq!(manager.queue_depth(), 1);
    assert_eq!(queue_rows(&manager), 1);
    assert!(manager.get(&queued_id).is_some());
}

#[test]
fn withdrawing_tells_a_waiting_launch_from_one_already_started() {
    let (_workspace, manager, running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-withdraw");
    assert!(!manager.withdraw_queued(&running_id).unwrap());
    assert!(manager.withdraw_queued(&queued_id).unwrap());
    assert_eq!(manager.queue_depth(), 0);
    assert!(manager.withdraw_queued(&queued_id).unwrap());
}

#[test]
fn a_patch_made_while_queued_survives_the_launch() {
    let (_workspace, manager, running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-patch");
    manager.patch(&queued_id, &json!({ "title": "mine", "pinned": true }));
    manager.cancel(&running_id).expect("cancel");
    wait_until("the queued session to run", QUEUE_WAIT, || {
        manager
            .get(&queued_id)
            .is_some_and(|rec| rec.status == SessionStatus::Running)
    });
    let record = manager.get(&queued_id).unwrap();
    assert_eq!(record.title.as_deref(), Some("mine"));
    assert!(record.pinned);
    manager.cancel(&queued_id).ok();
}

#[test]
fn an_import_skips_a_bad_entry_and_still_imports_the_rest() {
    let workspace = TempWorkspace::new("gw-queue-import-bad");
    let state_dir = workspace.path().join("state");
    let project_dir = workspace.path().join("project");
    ensure_dir(&state_dir);
    ensure_dir(&project_dir);
    let database = open_database(&state_dir).unwrap();
    run_sql(
        &database,
        "CREATE TRIGGER refuse_queue BEFORE INSERT ON session_queue WHEN NEW.priority = 99 BEGIN SELECT RAISE(ABORT, 'refused'); END",
    );
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let entries = [
        legacy_entry("good-a", &project, 0, "2026-01-01T00:00:00.000Z"),
        legacy_entry("bad", &project, 99, "2026-01-01T00:00:01.000Z"),
        legacy_entry("good-c", &project, 0, "garbage"),
    ];
    std::fs::write(
        state_dir.join(QUEUE_FILE_NAME),
        serde_json::to_string(&entries).unwrap(),
    )
    .unwrap();
    let manager = SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(HeldRunner::default()),
    );
    assert!(state_dir.join(QUEUE_IMPORTED_NAME).exists());
    assert!(manager.get("bad").is_none());
    let order: Vec<String> = manager
        .queue_list(None)
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(order, ["good-a", "good-c"]);
}

fn restarted(workspace: &TempWorkspace) -> Arc<SessionManager> {
    let state_dir = workspace.path().join("state");
    let projects = Arc::new(crate::projects::Projects::load(&state_dir));
    SessionManager::load_with_runner(
        &state_dir,
        Arc::new(Bus::new()),
        projects,
        Arc::new(HeldRunner::default()),
    )
}

#[test]
fn a_restart_fails_a_queued_session_whose_replay_row_is_missing_or_corrupt() {
    for (label, sql) in [
        ("missing", "DELETE FROM session_queue"),
        ("corrupt", "UPDATE session_queue SET request = '{broken'"),
    ] {
        let (workspace, manager, _running_id, queued_id) =
            queue_behind_a_running_session(&format!("gw-queued-boot-{label}"));
        manager.shutdown();
        run_sql(&manager.database, sql);
        drop(manager);
        let manager = restarted(&workspace);
        let record = manager.get(&queued_id).unwrap();
        assert_eq!(record.status, SessionStatus::Failed, "{label}");
        assert!(record
            .last_text
            .is_some_and(|text| text == QUEUE_ROW_UNUSABLE));
        assert_eq!(manager.queue_depth(), 0);
        assert_eq!(queue_rows(&manager), 0);
    }
}

#[test]
fn a_restart_deletes_replay_rows_no_readable_session_backs() {
    let (workspace, manager, _running_id, queued_id) =
        queue_behind_a_running_session("gw-queued-boot-orphan");
    manager.shutdown();
    run_sql(
        &manager.database,
        "INSERT INTO session_queue (session, priority, queued_at_ms, request) VALUES (987654, 0, 0, '{}')",
    );
    let unreadable = format!("UPDATE sessions SET data = '{{' WHERE id = '{queued_id}'");
    manager
        .database
        .write(|transaction| Ok(transaction.execute_batch(&unreadable)?))
        .unwrap();
    drop(manager);
    let manager = restarted(&workspace);
    assert_eq!(manager.queue_depth(), 0);
    let rows: i64 = manager
        .database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM session_queue", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(rows, 0);
}

#[test]
fn a_queued_session_without_a_cold_row_survives_a_restart() {
    let (workspace, manager, project_id, _runner) = held_manager("gw-queued-no-cold");
    let project = manager.projects.get(&project_id).expect("project");
    let mut record = sample_record();
    record.id = "no-cold".to_string();
    record.project_id = project_id.clone();
    record.project_name = project.name.clone();
    record.prompt = String::new();
    record.inputs = None;
    record.status = SessionStatus::Queued;
    let entry = legacy_entry("no-cold", &project, 0, &now_iso());
    manager.queue.enqueue(entry, &record).unwrap();
    drop(manager);
    let manager = restarted(&workspace);
    assert_eq!(
        manager.get("no-cold").unwrap().status,
        SessionStatus::Queued
    );
    assert_eq!(manager.queue_depth(), 1);
}

#[test]
fn the_event_list_of_a_session_past_its_window_includes_the_events_still_buffered_for_the_log() {
    use aidp_gateway_base::models::constants::session_events::MAX_LIVE_EVENTS;
    let workspace = TempWorkspace::new("gateway-buffered-events");
    let total = MAX_LIVE_EVENTS + 10;
    let (manager, live, id) = running_session_with_events(&workspace, total);
    assert!(lock(&live.events).first_index() > 0);
    let seen: Vec<u64> = manager
        .events(&id)
        .iter()
        .filter_map(|event| event["n"].as_u64())
        .collect();
    assert_eq!(seen.last().copied(), Some(total as u64 - 1));
    assert_eq!(seen.len(), total);
}

fn config_with_alias(alias: Option<&str>) -> aidp_agents::ProvidersConfig {
    let providers = alias
        .map(|id| serde_json::json!({ id: { "runner": "claude" } }))
        .unwrap_or_else(|| serde_json::json!({}));
    aidp_agents::ProvidersConfig::from_config_json(&serde_json::json!({ "providers": providers }))
        .unwrap()
}

fn alias_request(project_id: &str, alias: &str) -> StartRequest {
    StartRequest {
        provider: Some(alias.to_string()),
        ..prompt_request(project_id, None)
    }
}

#[test]
fn a_reload_adds_a_provider_to_new_launches_and_leaves_a_live_session_on_its_own() {
    let (_workspace, manager, project_id, _runner) = held_manager("gateway-reload-live");
    assert!(manager.start(alias_request(&project_id, "free")).is_err());
    manager.set_providers_config(config_with_alias(Some("free")));
    let Launch::Started(live) = manager.start(alias_request(&project_id, "free")).unwrap() else {
        panic!("the new provider must launch without a restart");
    };
    assert_eq!(live.provider.as_deref(), Some("free"));
    manager.set_providers_config(config_with_alias(None));
    assert!(
        manager.is_running(&live.id),
        "the live session is untouched"
    );
    assert_eq!(
        manager.get(&live.id).unwrap().provider.as_deref(),
        Some("free")
    );
    let Err(refused) = manager.start(alias_request(&project_id, "free")) else {
        panic!("a removed provider must not launch");
    };
    assert!(refused.to_string().contains("free"), "{refused}");
    manager.cancel(&live.id).unwrap();
}

#[test]
fn a_reload_drops_the_cooldown_and_the_rate_limit_of_a_removed_provider() {
    let (_workspace, manager, _project_id, _runner) = held_manager("gateway-reload-routing");
    manager.set_providers_config(config_with_alias(Some("free")));
    manager.start_cooldown("free");
    manager.start_cooldown("claude");
    manager.note_provider_rate_limit(
        "free",
        &RateLimitInfo {
            status: "allowed".to_string(),
            is_using_overage: false,
            five_hour: None,
            seven_day: None,
            observed_at: 0,
        },
    );
    manager.set_providers_config(config_with_alias(None));
    let routing = lock(&manager.routing);
    assert!(!routing.cooldowns.contains_key("free"));
    assert!(routing.cooldowns.contains_key("claude"));
    assert!(!routing.rate_limits.contains_key("free"));
    let persisted = crate::routing::load_cooldowns(&manager.state_dir, now_ms());
    assert!(!persisted.contains_key("free"));
}

#[test]
fn a_queued_launch_whose_provider_was_removed_fails_instead_of_running_on_another_one() {
    let (_workspace, manager, project_id, runner) = held_manager("gateway-reload-queued");
    manager.set_providers_config(config_with_alias(Some("free")));
    let Launch::Started(first) = manager.start(prompt_request(&project_id, None)).unwrap() else {
        panic!("the first launch must start");
    };
    let Launch::Queued(queued) = manager.start(alias_request(&project_id, "free")).unwrap() else {
        panic!("the second launch must queue behind the first");
    };
    manager.set_providers_config(config_with_alias(None));
    manager.cancel(&first.id).unwrap();
    wait_until("the queued launch to fail", QUEUE_WAIT, || {
        manager
            .get(&queued.id)
            .is_some_and(|r| r.status == SessionStatus::Failed)
    });
    let record = manager.get(&queued.id).unwrap();
    assert_eq!(record.status, SessionStatus::Failed, "{record:?}");
    assert_eq!(manager.queue_depth(), 0);
    assert_eq!(spawned(&runner), 1, "nothing was spawned for it");
}

#[test]
fn a_client_body_cannot_set_the_routing_role_or_stage_but_the_stored_request_keeps_them() {
    let body = serde_json::json!({
        "projectId": "p", "provider": "auto", "routeRole": "reviewer", "routeStage": "review"
    });
    let from_client = StartRequest::from_public_body(body.clone()).unwrap();
    assert_eq!(
        (from_client.route_role, from_client.route_stage),
        (None, None)
    );
    let stored: StartRequest = serde_json::from_value(body).unwrap();
    let replayed: StartRequest =
        serde_json::from_value(serde_json::to_value(&stored).unwrap()).unwrap();
    assert_eq!(replayed.route_role.as_deref(), Some("reviewer"));
    assert_eq!(replayed.route_stage.as_deref(), Some("review"));
}

/// Cancel, interrupt and reply on a session with no live agent are conflicts (`409`).
#[test]
fn controlling_a_session_that_is_not_running_is_a_conflict() {
    let workspace = TempWorkspace::new("sessions-not-running");
    let manager = manager_in(&workspace);
    for refusal in [
        manager.cancel("absent"),
        manager.interrupt("absent"),
        manager.reply("absent", &serde_json::json!({ "text": "hi" })),
    ] {
        let error = refusal.unwrap_err();
        assert!(
            matches!(
                error.downcast_ref::<aidp_core::domain_error::DomainError>(),
                Some(aidp_core::domain_error::DomainError::Conflict(_))
            ),
            "{error:#}"
        );
    }
}

fn window_info(five_hour: Option<f64>, seven_day: Option<f64>, resets_at: i64) -> RateLimitInfo {
    let window = |utilization| RateLimitWindow {
        utilization,
        resets_at,
    };
    RateLimitInfo {
        status: "allowed".to_string(),
        is_using_overage: false,
        five_hour: five_hour.map(window),
        seven_day: seven_day.map(window),
        observed_at: 1_000_000,
    }
}

#[test]
fn a_rate_limit_without_a_window_keeps_the_current_one_until_it_resets() {
    let (_workspace, manager, _project_id, _runner) = held_manager("gateway-rate-limit-merge");
    manager.on_rate_limit(window_info(Some(0.5), Some(0.2), 4_000));
    manager.on_rate_limit(window_info(Some(0.6), None, 4_000));
    let kept = manager.rate_limit().expect("snapshot");
    assert_eq!(kept.five_hour.expect("five hour").utilization, 0.6);
    assert_eq!(kept.seven_day.expect("seven day").utilization, 0.2);
    let mut after_reset = window_info(Some(0.1), None, 4_000);
    after_reset.observed_at = 5_000_000;
    manager.on_rate_limit(after_reset);
    assert!(manager.rate_limit().expect("snapshot").seven_day.is_none());
}

#[test]
fn the_known_subscription_survives_a_restart_after_the_session_window_reset() {
    let (_workspace, manager, _project_id, _runner) = held_manager("gateway-known-subscription");
    assert!(manager.known_subscription().is_none());
    crate::usage::append_rate_limit(
        &manager.state_dir,
        &window_info(Some(0.5), Some(1.0), 4_000),
    );
    assert!(manager.rate_limit().is_none());
    let known = manager.known_subscription().expect("from the history");
    assert_eq!(known.seven_day.expect("seven day").utilization, 1.0);
}

#[test]
fn patch_sets_and_clears_color_and_icon() {
    let (_workspace, manager, project_id, runner) = held_manager("gw-patch-look");
    scratch_session(&manager, &runner.git, &project_id, "sess-look");
    let set = manager
        .patch("sess-look", &json!({ "color": "#ff8800", "icon": "star" }))
        .expect("known session");
    assert_eq!(set.color.as_deref(), Some("#ff8800"));
    assert_eq!(set.icon.as_deref(), Some("star"));
    let cleared = manager
        .patch("sess-look", &json!({ "color": null }))
        .expect("known session");
    assert_eq!(cleared.color, None);
    assert_eq!(cleared.icon.as_deref(), Some("star"));
}

#[test]
fn with_id_lock_drops_entry_after_panic() {
    let (_workspace, manager, _project_id, _runner) = held_manager("gw-id-lock-panic");
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        manager.with_id_lock("sess-panic", || -> () {
            panic!("boom");
        });
    }));
    assert!(panicked.is_err());
    assert!(!lock(&manager.id_locks).contains_key("sess-panic"));
    let ran = manager.with_id_lock("sess-panic", || 42);
    assert_eq!(ran, 42);
    assert!(!lock(&manager.id_locks).contains_key("sess-panic"));
}

/// The limit applies after the origin filter: many runs never push the chats out of their list.
#[test]
fn the_origin_filter_applies_before_the_limit() {
    let workspace = TempWorkspace::new("gateway-origin-filter");
    let manager = manager_in(&workspace);
    seed_many(&manager);
    let mut chat = sample_record();
    chat.id = "chat".to_string();
    chat.started_at = "2026-01-01T00:00:00.000Z".to_string();
    chat.origin = Origin::new("studio-chat");
    crate::session_db::save(&manager.database, &chat).unwrap();
    let found = manager.query(&SessionQuery {
        origins: Some(vec!["studio-chat".to_string()]),
        limit: Some(30),
        ..SessionQuery::default()
    });
    let ids: Vec<&str> = found.iter().map(|record| record.id.as_str()).collect();
    assert_eq!(ids, ["chat"]);
}

/// A path seen in a tool result still raises a chat-level image event when cited in assistant text.
#[test]
fn a_tool_result_image_does_not_suppress_the_same_image_in_chat_text() {
    const SESSION_ID: &str = "live-img-dedup";
    const TOOL_USE_ID: &str = "t1";
    const PREVIEW_FILE: &str = "preview.png";
    const IMAGE_KIND: &str = "image";
    const KIND_FIELD: &str = "kind";
    const TOOL_USE_ID_FIELD: &str = "toolUseId";
    let (workspace, manager, _project_id, _runner) = held_manager("gateway-image-chat-dedup");
    let png = workspace.path().join("project").join(PREVIEW_FILE);
    std::fs::write(&png, b"png").expect("write preview");
    let live = Arc::new(Live {
        held: Mutex::default(),
        open_subagents: Mutex::default(),
        handle: Mutex::new(None),
        events: Mutex::new(crate::models::event_window::EventWindow::default()),
        log: Mutex::new(crate::models::event_log::EventLog::new(
            manager.events_file(SESSION_ID),
        )),
        last_turn_error: AtomicBool::new(false),
        provider_error: Mutex::new(None),
        workflow_runs: Mutex::new(HashSet::new()),
        workflow_stop: Arc::new(AtomicBool::new(false)),
        image_paths: Default::default(),
        message_text: Default::default(),
        permission_requests: Mutex::new(std::collections::VecDeque::new()),
        question_queue: Default::default(),
    });
    let mut record = sample_record();
    record.id = SESSION_ID.to_string();
    record.status = SessionStatus::Running;
    record.cwd = workspace
        .path()
        .join("project")
        .to_string_lossy()
        .into_owned();
    lock(&manager.index).insert(SESSION_ID.to_string(), Arc::new(record));
    lock(&manager.live).insert(SESSION_ID.to_string(), live.clone());

    let path_str = png.to_string_lossy().into_owned();
    manager.apply_agent_event(
        SESSION_ID,
        &live,
        AgentEvent::ToolResult {
            id: TOOL_USE_ID.to_string(),
            output: json!(format!("SAVED: {path_str}")),
            is_error: false,
        },
        None,
        None,
    );
    let media = format!("MEDIA:{path_str}");
    let (head, tail) = media.split_at(media.len() - 2);
    manager.apply_agent_event(
        SESSION_ID,
        &live,
        AgentEvent::Text {
            text: head.to_string(),
        },
        None,
        None,
    );
    manager.apply_agent_event(
        SESSION_ID,
        &live,
        AgentEvent::Text {
            text: format!("{tail}\n{path_str}"),
        },
        None,
        None,
    );
    manager.apply_agent_event(
        SESSION_ID,
        &live,
        AgentEvent::TurnEnded {
            is_error: false,
            subtype: None,
            result: String::new(),
            cost_usd: None,
            usage: None,
            duration_ms: None,
        },
        None,
        None,
    );
    manager.apply_agent_event(
        SESSION_ID,
        &live,
        AgentEvent::Text { text: media },
        None,
        None,
    );

    let tool_ids: Vec<Option<String>> = manager
        .events(SESSION_ID)
        .into_iter()
        .filter(|event| event[KIND_FIELD] == IMAGE_KIND)
        .map(|event| event[TOOL_USE_ID_FIELD].as_str().map(str::to_string))
        .collect();
    assert_eq!(tool_ids, vec![Some(TOOL_USE_ID.to_string()), None, None]);
}

/// A chat created long ago but used today comes before a newer one left alone since; ending changes nothing.
#[test]
fn the_activity_order_follows_the_last_message() {
    let workspace = TempWorkspace::new("gateway-activity-order");
    let manager = manager_in(&workspace);
    for (id, started, ended, active) in [
        ("used-today", "2026-10-01", "2026-10-09", Some("2026-10-08")),
        ("left-alone", "2026-10-05", "2026-10-09", Some("2026-10-05")),
        ("before-the-field", "2026-10-02", "2026-10-07", None),
    ] {
        let mut chat = sample_record();
        chat.id = id.to_string();
        chat.started_at = started.to_string();
        chat.ended_at = Some(ended.to_string());
        chat.last_activity_at = active.map(str::to_string);
        crate::session_db::save(&manager.database, &chat).unwrap();
    }
    let found = manager.query(&SessionQuery {
        by_activity: true,
        limit: Some(2),
        ..SessionQuery::default()
    });
    let ids: Vec<&str> = found.iter().map(|record| record.id.as_str()).collect();
    assert_eq!(ids, ["used-today", "before-the-field"]);
}

/// A workflow session leaves the list once its ticket is merged (`done`) or cancelled; without a known ticket, once old.
#[test]
fn the_open_ticket_filter_drops_merged_and_cancelled_tickets() {
    const INSERT_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, data, created_at_ms, updated_at_ms) VALUES (?1, 's', ?2, 'github', 'task', 0, 't', '{}', 0, 0)";
    let workspace = TempWorkspace::new("gateway-open-tickets");
    let manager = manager_in(&workspace);
    let (old, recent) = ("2026-10-01", "2026-10-09");
    for (key, status, active) in [
        ("GH-1", Some("in-review"), old),
        ("GH-2", Some("done"), recent),
        ("GH-3", Some("cancelled"), recent),
        ("owner/repo#4", None, recent),
        ("owner/repo#5", None, old),
    ] {
        let mut session = sample_record();
        session.id = key.to_string();
        session.target = Some(key.to_string());
        session.last_activity_at = Some(active.to_string());
        session.origin = Origin::new("run");
        crate::session_db::save(&manager.database, &session).unwrap();
        if let Some(status) = status {
            manager
                .database
                .write(|transaction| Ok(transaction.execute(INSERT_TICKET, [key, status])?))
                .unwrap();
        }
    }
    let found = manager.query(&SessionQuery {
        open_ticket_since: Some("2026-10-05".to_string()),
        by_activity: true,
        ..SessionQuery::default()
    });
    let ids: Vec<&str> = found.iter().map(|record| record.id.as_str()).collect();
    assert_eq!(ids, ["owner/repo#4", "GH-1"]);
}

/// The in-memory shortcut of an open status knows neither the ticket filter nor the activity order.
#[test]
fn an_open_status_query_still_applies_the_ticket_filter_and_the_activity_order() {
    const INSERT_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, data, created_at_ms, updated_at_ms) VALUES (?1, 's', ?2, 'github', 'task', 0, 't', '{}', 0, 0)";
    let workspace = TempWorkspace::new("gateway-open-status-filters");
    let manager = manager_in(&workspace);
    for (key, status, started, active) in [
        ("GH-1", "in-review", "2026-10-01", "2026-10-09"),
        ("GH-2", "done", "2026-10-02", "2026-10-08"),
        ("GH-3", "in-review", "2026-10-03", "2026-10-07"),
    ] {
        let mut session = sample_record();
        session.id = key.to_string();
        session.target = Some(key.to_string());
        session.status = SessionStatus::Running;
        session.started_at = started.to_string();
        session.ended_at = None;
        session.last_activity_at = Some(active.to_string());
        session.origin = Origin::new("run");
        crate::session_db::save(&manager.database, &session).unwrap();
        lock(&manager.index).insert(key.to_string(), Arc::new(session));
        manager
            .database
            .write(|transaction| Ok(transaction.execute(INSERT_TICKET, [key, status])?))
            .unwrap();
    }
    let found = manager.query(&SessionQuery {
        status: Some(SessionStatus::Running),
        open_ticket_since: Some("2026-10-05".to_string()),
        by_activity: true,
        ..SessionQuery::default()
    });
    let ids: Vec<&str> = found.iter().map(|record| record.id.as_str()).collect();
    assert_eq!(ids, ["GH-1", "GH-3"]);
}

#[test]
fn a_launch_with_a_budget_cap_of_zero_or_less_is_refused() {
    let (_workspace, manager, project_id, _runner) = held_manager("gw-zero-budget");
    for cap in [0.0, -1.0] {
        let request = StartRequest {
            max_budget_usd: Some(cap),
            ..prompt_request(&project_id, None)
        };
        let refused = manager.start(request).err().expect("the launch is refused");
        assert_eq!(refused.to_string(), "maxBudgetUsd must be greater than 0");
    }
    assert!(manager.live().is_empty());
}

#[test]
fn paging_goes_past_a_page_of_unreadable_sessions() {
    let workspace = TempWorkspace::new("gateway-unreadable-page");
    let manager = manager_in(&workspace);
    for index in 0..=aidp_gateway_base::models::constants::session_sql::SESSION_PAGE_SIZE {
        let mut record = sample_record();
        record.id = format!("sess-{index:04}");
        crate::session_db::save(&manager.database, &record).unwrap();
    }
    run_sql(
        &manager.database,
        "UPDATE sessions SET data = '{' WHERE id <> 'sess-0000'",
    );
    let read: Vec<String> = manager
        .stream(SessionQuery::default())
        .into_iter()
        .map(|record| record.id)
        .collect();
    assert_eq!(read, ["sess-0000"]);
}

#[test]
fn a_claude_alias_session_can_fork_its_conversation() {
    let workspace = TempWorkspace::new("gateway-alias-fork");
    let manager =
        manager_in(&workspace).with_providers_config(config_with_alias(Some("claude-alias")));
    let mut record = sample_record();
    record.provider = Some("claude-alias".to_string());
    record.provider_session_id = Some("conversation-1".to_string());
    assert!(manager.can_fork(&record));
    record.provider_session_id = None;
    record.claude_session_id = None;
    assert!(!manager.can_fork(&record));
}

#[test]
fn rate_limits_received_together_do_not_undo_each_other() {
    let workspace = TempWorkspace::new("gateway-rate-limit-race");
    let manager = manager_in(&workspace);
    let observed_at = aidp_gateway_base::time::now_ms();
    let window = |utilization| {
        Some(RateLimitWindow {
            utilization,
            resets_at: observed_at / 1000 + 3600,
        })
    };
    let info = |five_hour, seven_day| RateLimitInfo {
        status: "allowed".to_string(),
        is_using_overage: false,
        five_hour,
        seven_day,
        observed_at,
    };
    for round in 1..=200 {
        let utilization = f64::from(round) / 1000.0;
        std::thread::scope(|scope| {
            scope.spawn(|| manager.on_rate_limit(info(window(utilization), None)));
            scope.spawn(|| manager.on_rate_limit(info(None, window(utilization))));
        });
        let held = manager.rate_limit().expect("a snapshot is held");
        assert_eq!(held.five_hour, window(utilization));
        assert_eq!(held.seven_day, window(utilization));
    }
}

#[test]
fn a_search_ignores_the_case_of_accented_letters_in_memory_and_in_the_database() {
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    let mut record = sample_record();
    record.title = Some("Étude des coûts".to_string());
    assert!(crate::session_db::save(&database, &record).unwrap());
    let query = aidp_gateway_base::models::session_query::SessionQuery {
        text: Some("étude".to_string()),
        ..Default::default()
    };

    assert!(matches_q(&record, "étude"));
    assert_eq!(crate::session_db::query(&database, &query).len(), 1);
}

#[test]
fn deleting_a_session_drops_its_mcp_choice() {
    let workspace = TempWorkspace::new("session-mcp-purge");
    let manager = SessionManager::load_with_runner(
        &workspace.child("state"),
        Arc::new(Bus::new()),
        Arc::new(Projects::load(&workspace.child("state"))),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    );
    detail_session(&manager, "gone", SessionStatus::Done, 0, false);
    manager.mcp_hub.mark_hub("gone").unwrap();

    assert_eq!(manager.delete("gone"), Ok(true));

    assert!(!manager.mcp_hub.session("gone").hub);
}

#[test]
fn the_next_queued_entry_is_only_one_of_the_freed_workspace() {
    let waiting: Vec<aidp_gateway_base::models::queued_launch::QueuedLaunch> = ["/repo", "/wt"]
        .into_iter()
        .map(|key| {
            serde_json::from_value(serde_json::json!({
                "id": key,
                "projectId": "p1",
                "projectName": "P1",
                "engine": "v7",
                "status": "queued",
                "queuedAt": "2026-01-01T00:00:00.000Z",
                "origin": { "kind": "api" },
                "workspaceKey": key,
                "request": {},
            }))
            .unwrap()
        })
        .collect();

    let next = session_queue::next_queued(&waiting, "/wt", "p1").expect("worktree entry");

    assert_eq!(next.workspace_key.as_deref(), Some("/wt"));
    assert!(session_queue::next_queued(&waiting[..1], "/wt", "p1").is_none());
}
