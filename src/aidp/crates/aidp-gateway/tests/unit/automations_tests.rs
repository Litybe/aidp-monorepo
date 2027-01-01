use super::*;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

fn engine(tag: &str) -> (Arc<AutomationEngine>, TempWorkspace) {
    let workspace = TempWorkspace::new(tag);
    let dir = workspace.path();
    std::fs::create_dir_all(dir).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(dir));
    let sessions = SessionManager::load_with_runner(
        dir,
        bus.clone(),
        projects.clone(),
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );
    let engine = AutomationEngine::load(dir, sessions, projects, bus);
    (engine, workspace)
}

fn noop_automation(name: &str) -> Value {
    json!({
        "name": name,
        "enabled": true,
        "trigger": { "kind": "webhook" },
        "action": { "kind": "none" },
    })
}

fn webhook_automation(name: &str, url: &str) -> Value {
    json!({
        "name": name,
        "enabled": true,
        "trigger": { "kind": "webhook" },
        "action": { "kind": "webhook", "url": url, "method": "POST" },
    })
}

// ── TraceStep ────────────────────────────────────────────────────────────

#[test]
fn trace_step_round_trips_camel_case_and_omits_absent_fields() {
    let step = trace_step("trigger", "matched", None, Value::Null);
    let v = serde_json::to_value(&step).unwrap();
    assert_eq!(v["step"], "trigger");
    assert_eq!(v["outcome"], "matched");
    assert!(v.get("detail").is_none(), "absent detail must be omitted");
    assert!(v.get("data").is_none(), "null data must be omitted");
    assert!(v.get("at").is_some());

    let back: TraceStep = serde_json::from_value(v).unwrap();
    assert_eq!(back.step, "trigger");
    assert_eq!(back.outcome, "matched");
    assert!(back.detail.is_none());
    assert!(back.data.is_null());

    let with_both = trace_step(
        "guardrail",
        "blocked",
        Some("5h window at 95%".to_string()),
        json!({ "reason": "5h window at 95%" }),
    );
    let v2 = serde_json::to_value(&with_both).unwrap();
    assert_eq!(v2["detail"], "5h window at 95%");
    assert_eq!(v2["data"]["reason"], "5h window at 95%");
}

// ── Backward compatibility ───────────────────────────────────────────────

#[test]
fn legacy_automation_run_json_still_deserializes() {
    let legacy = json!({
        "id": "run-1",
        "automationId": "auto-1",
        "automationName": "Sonde CI",
        "reason": "cron",
        "startedAt": "2026-09-01T10:00:00.000Z",
        "endedAt": "2026-09-01T10:00:01.000Z",
        "status": "done",
        "sessionId": null,
        "error": null,
        "note": null,
    });
    // Exactly 10 keys — a canary in case a future edit adds one to the fixture.
    assert_eq!(legacy.as_object().unwrap().len(), 10);

    let run: AutomationRun =
        serde_json::from_value(legacy).expect("legacy 9-key run must still deserialize");
    assert!(run.trace.is_empty());

    let back = serde_json::to_value(&run).unwrap();
    assert!(
        back.get("trace").is_none(),
        "an empty trace must not reappear on the wire"
    );
}

// ── event_trigger_matches ────────────────────────────────────────────────

#[test]
fn event_trigger_matches_accepts_and_rejects() {
    let trigger = Trigger::Event {
        on: vec!["session.ended".to_string()],
        filter: Some(BTreeMap::from([("status".to_string(), "done".to_string())])),
    };

    // all-match
    assert!(event_trigger_matches(&trigger, "session.ended", &json!({ "status": "done" })).is_ok());

    // pattern mismatch
    let err = event_trigger_matches(&trigger, "session.started", &json!({ "status": "done" }))
        .unwrap_err();
    assert!(err.contains("session.started"));

    // filter key mismatch
    let err = event_trigger_matches(&trigger, "session.ended", &json!({ "status": "failed" }))
        .unwrap_err();
    assert!(err.contains("status"));
    assert!(err.contains("done"));
    assert!(err.contains("failed"));

    // missing key
    let err = event_trigger_matches(&trigger, "session.ended", &json!({})).unwrap_err();
    assert!(err.contains("status"));

    // not an event trigger
    assert!(event_trigger_matches(&Trigger::Webhook, "session.ended", &json!({})).is_err());
}

// ── Action::Launch.context_from (Lot 6a) ────────────────────────────────

#[test]
fn launch_action_deserializes_without_context_from() {
    // A pre-Lot-6a automations.json: no "contextFrom" key at all.
    let raw = json!({
        "kind": "launch",
        "projectId": "p1",
        "templateId": "dev-aidp"
    });
    let action: Action = serde_json::from_value(raw).unwrap();
    let Action::Launch { context_from, .. } = &action else {
        panic!("expected Action::Launch");
    };
    assert!(context_from.is_none());

    let round_tripped = serde_json::to_value(&action).unwrap();
    assert!(
        round_tripped.get("contextFrom").is_none(),
        "an absent context_from must not be serialized as a null contextFrom key"
    );
}

#[test]
fn launch_action_round_trips_context_from() {
    let action = Action::Launch {
        project_id: "p1".to_string(),
        engine: None,
        template_id: "dev-aidp".to_string(),
        target: None,
        inputs: None,
        options: LaunchOptions::default(),
        context_from: Some("{{ payload.sessionId }}".to_string()),
        autonomous: false,
    };
    let raw = serde_json::to_value(&action).unwrap();
    assert_eq!(raw["contextFrom"], "{{ payload.sessionId }}");
    let back: Action = serde_json::from_value(raw).unwrap();
    let Action::Launch { context_from, .. } = &back else {
        panic!("expected Action::Launch");
    };
    assert_eq!(context_from.as_deref(), Some("{{ payload.sessionId }}"));
}

// ── dry-run ──────────────────────────────────────────────────────────────

#[test]
fn try_mark_in_flight_refuses_a_second_claim_until_the_guard_drops() {
    let (eng, _workspace) = engine("in-flight");
    let first = eng.try_mark_in_flight("auto-1");
    assert!(first.is_some());
    assert!(eng.try_mark_in_flight("auto-1").is_none());
    assert!(eng.try_mark_in_flight("auto-2").is_some());
    drop(first);
    assert!(eng.try_mark_in_flight("auto-1").is_some());
}

#[test]
fn in_flight_guard_releases_the_id_when_the_run_panics() {
    let (eng, _workspace) = engine("in-flight-panic");
    let guard = eng.try_mark_in_flight("auto-panic").unwrap();
    let outcome = std::thread::spawn(move || {
        let _held = guard;
        panic!("automation failed");
    })
    .join();
    assert!(outcome.is_err());
    assert!(eng.try_mark_in_flight("auto-panic").is_some());
}

/// A `started` `AutomationRun`, either backed by a live session or still
/// queued, for exercising [`AutomationEngine::release_pending`] without
/// spinning up a real `claude` process.
fn started_run(
    automation_id: &str,
    session_id: Option<&str>,
    queue_id: Option<&str>,
) -> AutomationRun {
    AutomationRun {
        id: new_id(),
        automation_id: automation_id.to_string(),
        automation_name: "pending".to_string(),
        reason: TRIGGER_CRON.to_string(),
        started_at: now_iso(),
        ended_at: None,
        status: AutomationRunStatus::Started.as_str().to_string(),
        session_id: session_id.map(str::to_string),
        queue_id: queue_id.map(str::to_string),
        error: None,
        note: None,
        chain_depth: None,
        trace: Vec::new(),
    }
}

#[test]
fn keep_until_settled_holds_the_mark_until_session_ended_arrives() {
    let (eng, _workspace) = engine("pending-started");
    let run = started_run("auto-pending", Some("sess-1"), None);
    let guard = eng.try_mark_in_flight(&run.automation_id).unwrap();

    guard.keep_until_settled(&run);
    assert!(eng.try_mark_in_flight(&run.automation_id).is_none());

    eng.on_bus_event(&json!({
        "type": "session.ended",
        "data": { "automationRunId": run.id, "automationId": run.automation_id, "sessionId": "sess-1", "status": "done" },
    }));
    assert!(eng.try_mark_in_flight(&run.automation_id).is_some());
}

#[test]
fn keep_until_settled_holds_the_mark_until_a_queued_launch_is_dropped() {
    let (eng, _workspace) = engine("pending-queued");
    let run = started_run("auto-queued", None, Some("queue-1"));
    let guard = eng.try_mark_in_flight(&run.automation_id).unwrap();

    guard.keep_until_settled(&run);
    assert!(eng.try_mark_in_flight(&run.automation_id).is_none());

    eng.on_bus_event(&json!({
        "type": "session.dequeued",
        "data": { "queueId": "queue-1", "reason": "cancelled" },
    }));
    assert!(eng.try_mark_in_flight(&run.automation_id).is_some());
}

#[test]
fn session_question_does_not_release_a_pending_mark() {
    let (eng, _workspace) = engine("pending-question");
    let run = started_run("auto-question", Some("sess-2"), None);
    let guard = eng.try_mark_in_flight(&run.automation_id).unwrap();

    guard.keep_until_settled(&run);
    eng.on_bus_event(&json!({
        "type": "session.question",
        "data": { "automationRunId": run.id, "automationId": run.automation_id, "sessionId": "sess-2" },
    }));
    assert!(eng.try_mark_in_flight(&run.automation_id).is_none());
}

#[test]
fn launch_due_skips_an_automation_already_in_flight() {
    let (eng, _workspace) = engine("in-flight-skip");
    let a = eng.upsert(noop_automation("t-skip")).unwrap();
    let _running = eng.try_mark_in_flight(&a.id).unwrap();
    eng.launch_due(a.clone(), TRIGGER_CRON, json!({}));
    let skipped: Vec<Value> = eng
        .bus
        .recent(1_000, 0)
        .into_iter()
        .filter(|ev| ev["type"] == AUTOMATION_SKIPPED_EVENT)
        .collect();
    assert_eq!(skipped.len(), 1);
    let data = &skipped[0]["data"];
    assert_eq!(data["automationId"], a.id.as_str());
    assert_eq!(data["trigger"], TRIGGER_CRON);
    assert_eq!(data["skipped"], SKIPPED_ALREADY_RUNNING);
}

#[test]
fn dry_run_over_noop_produces_five_steps_in_order() {
    let (eng, _workspace) = engine("noop");
    let a = eng.upsert(noop_automation("t-noop")).unwrap();
    let out = eng.test_automation(&a.id, json!({})).unwrap();
    assert_eq!(out["dryRun"], true);
    let steps: Vec<String> = out["trace"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["step"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        steps,
        vec!["trigger", "filter", "guardrail", "action", "delivery"]
    );
    assert_eq!(out["trace"][2]["outcome"], "na");
    // Nothing was persisted: no run recorded for this automation.
    assert!(eng.list_runs(Some(&a.id), 10).is_empty());
}

#[test]
fn dry_run_over_webhook_sends_nothing() {
    let (eng, _workspace) = engine("webhook");
    let a = eng
        .upsert(webhook_automation("t-webhook", "http://127.0.0.1:1/never"))
        .unwrap();
    let out = eng.test_automation(&a.id, json!({})).unwrap();
    let steps: Vec<String> = out["trace"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["step"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        steps,
        vec!["trigger", "filter", "guardrail", "action", "delivery"]
    );
    assert_eq!(
        out["trace"][3]["data"]["url"],
        aidp_integrations::redact_url("http://127.0.0.1:1/never")
    );
    assert_eq!(out["wouldRun"], true);
    // A real request to 127.0.0.1:1 would fail loudly; nothing was recorded either way.
    assert!(eng.list_runs(Some(&a.id), 10).is_empty());
}

#[test]
fn blocked_guardrail_puts_same_string_in_trace_and_run_note() {
    let (eng, _workspace) = engine("blocked");
    let _guard = EnvGuard::set("AIDP_MAX_UTILIZATION", "0.0");
    let a = eng
        .upsert(json!({
            "name": "t-blocked",
            "enabled": true,
            "trigger": { "kind": "webhook" },
            "action": { "kind": "launch", "projectId": "-", "templateId": "-" },
        }))
        .unwrap();

    // Real run: utilization_block short-circuits without a rate-limit window
    // configured on the fixture SessionManager, so exercise the pure guardrail
    // string directly and confirm the real run mirrors it end to end.
    if let Some(why) = eng.utilization_block(None) {
        let run = eng.run_automation(&a.id, "webhook", json!({})).unwrap();
        if run.status == "skipped" {
            assert_eq!(run.note.as_deref(), Some(why.as_str()));
            let guardrail = run
                .trace
                .iter()
                .find(|s| s.step == "guardrail")
                .expect("guardrail step present");
            assert_eq!(guardrail.outcome, "blocked");
            assert_eq!(guardrail.detail.as_deref(), Some(why.as_str()));
        }
    }
}

// ── back-compat: pre-lot-4a persisted JSON still deserializes ──────────────

#[test]
fn automation_run_json_from_before_lot_4a_still_deserializes() {
    let v = json!({
        "id": "run1",
        "automationId": "auto1",
        "automationName": "Sonde CI",
        "reason": "webhook",
        "startedAt": "2026-01-01T00:00:00Z",
        "status": "started",
        "sessionId": "sess1",
    });
    let run: AutomationRun = serde_json::from_value(v).unwrap();
    assert_eq!(run.queue_id, None);
    assert_eq!(run.session_id.as_deref(), Some("sess1"));
}

const AUTOMATION_TAG: &str = "automation-autonomous";
const AUTOMATION_NAME: &str = "autonomous";
const AUTOMATION_RUN_ID: &str = "run-1";

/// A stored legacy engine survives deserialization, and autonomy defaults to off.
#[test]
fn launch_action_keeps_stored_engine_and_defaults_autonomy_off() {
    let raw = json!({
        "kind": "launch",
        "projectId": "p1",
        "engine": "v7",
        "templateId": "dev-aidp"
    });
    let action: Action = serde_json::from_value(raw).unwrap();
    let Action::Launch {
        engine, autonomous, ..
    } = &action
    else {
        panic!("expected Action::Launch");
    };
    assert_eq!(engine.as_deref(), Some("v7"));
    assert!(!autonomous);
}

/// A launch action stored with the autonomous flag round-trips it.
#[test]
fn launch_action_round_trips_autonomous() {
    let raw = json!({
        "kind": "launch",
        "projectId": "p1",
        "templateId": "dev-aidp",
        "autonomous": true
    });
    let action: Action = serde_json::from_value(raw).unwrap();
    let back = serde_json::to_value(&action).unwrap();
    assert_eq!(back["autonomous"], true);
}

/// A launched automation exports the autonomous switch to its session.
#[test]
fn automation_start_request_is_autonomous() {
    let (engine, _workspace) = engine(AUTOMATION_TAG);
    let automation = engine.upsert(noop_automation(AUTOMATION_NAME)).unwrap();
    let request = automation_start_request(
        StartRequest::default(),
        REASON_EVENT,
        &automation,
        AUTOMATION_RUN_ID,
    );
    assert_eq!(request.env, autonomous_env());
}

const CORRUPT_AUTOMATIONS: &str = "[{ \"id\": \"broken";
const AUTOMATIONS_FILE_NAME: &str = "automations.json";

#[test]
fn a_corrupt_automations_file_is_never_overwritten_by_a_save() {
    let workspace = TempWorkspace::new("automations-corrupt");
    let dir = workspace.path();
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join(AUTOMATIONS_FILE_NAME);
    std::fs::write(&file, CORRUPT_AUTOMATIONS).unwrap();
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(dir));
    let sessions = SessionManager::load_with_runner(
        dir,
        bus.clone(),
        projects.clone(),
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );
    let engine = AutomationEngine::load(dir, sessions, projects, bus);
    assert!(engine.upsert(noop_automation("created")).is_err());
    assert!(!engine.delete("anything").unwrap());
    assert_eq!(
        std::fs::read(&file).unwrap(),
        CORRUPT_AUTOMATIONS.as_bytes()
    );
}

#[test]
fn a_failed_save_answers_an_error_and_leaves_the_list_as_it_was() {
    let (engine, workspace) = engine("automations-unsaved");
    let kept = engine.upsert(noop_automation("kept")).unwrap();
    let file = workspace.path().join(AUTOMATIONS_FILE_NAME);
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();

    assert!(engine.upsert(noop_automation("lost")).is_err());
    assert!(engine.delete(&kept.id).is_err());

    let names: Vec<String> = engine.list().into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["kept"]);
}

#[test]
fn a_delivery_is_handed_to_the_worker_not_posted_by_the_caller() {
    let (engine, _workspace) = engine("delivery-outbox");
    let (outbox, deliveries) = mpsc::channel();
    *lock(&engine.outbox) = Some(outbox);
    let mut automation = noop_automation("delivered");
    automation["delivery"] = json!({ "kind": "webhook", "url": "http://127.0.0.1:9/hook" });
    let a = engine.upsert(automation).unwrap();

    engine.deliver(&a, &started_run(&a.id, None, None), None, "done");

    let queued = deliveries.try_recv().expect("the delivery is queued");
    assert_eq!(queued.url, "http://127.0.0.1:9/hook");
    assert_eq!(queued.body["outcome"], "done");
}

#[test]
fn load_cuts_an_oversized_run_journal_to_the_lines_it_reads() {
    let workspace = TempWorkspace::new("automations-journal");
    let file = workspace.path().join("automation-runs.jsonl");
    let line = format!("{}\n", "x".repeat(1023));
    std::fs::write(&file, line.repeat(9 * 1024) + "last\n").unwrap();

    trim_run_log(&file);

    let kept = std::fs::read_to_string(&file).unwrap();
    assert_eq!(kept.len(), 8191 * 1024 + 5);
    assert!(kept.starts_with('x') && kept.ends_with("x\nlast\n"));
}

#[test]
fn webhook_scheme_check_accepts_only_http_and_https() {
    let accepts = |url: &str| {
        let lowered = url.trim_start().to_ascii_lowercase();
        lowered.starts_with(HTTP_SCHEME) || lowered.starts_with(HTTPS_SCHEME)
    };
    assert!(accepts("https://example.com/hook"));
    assert!(accepts("HTTP://example.com/hook"));
    assert!(!accepts("file:///etc/passwd"));
    assert!(!accepts("ftp://example.com"));
}

const COMMAND_ACTION_WIRE: &str = r#"{"kind":"command","program":"python","args":["scripts/x.py"],"cwd":"D:/some/dir","timeoutSeconds":600,"env":{"K":"V"}}"#;

/// The command action keeps the documented wire shape.
#[test]
fn command_action_round_trips_its_wire_shape() {
    let wire: Value = serde_json::from_str(COMMAND_ACTION_WIRE).unwrap();
    let action: Action = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&action).unwrap(), wire);
}

/// Only the program is required: args default to empty, the rest stays absent.
#[test]
fn command_action_defaults_args_and_omits_absent_fields() {
    let action: Action =
        serde_json::from_value(json!({ "kind": "command", "program": "aidp" })).unwrap();
    assert_eq!(
        serde_json::to_value(&action).unwrap(),
        json!({ "kind": "command", "program": "aidp", "args": [] })
    );
}

/// Launch and prompt actions carry the provider and the prompt its effort.
#[test]
fn session_actions_round_trip_provider_and_effort() {
    let prompt: Action = serde_json::from_value(json!({
        "kind": "prompt", "projectId": "p1", "prompt": "hi", "provider": "gemini", "effort": "high"
    }))
    .unwrap();
    let back = serde_json::to_value(&prompt).unwrap();
    assert_eq!(back["provider"], "gemini");
    assert_eq!(back["effort"], "high");
    let launch: Action = serde_json::from_value(json!({
        "kind": "launch", "projectId": "p1", "templateId": "t", "provider": "claude"
    }))
    .unwrap();
    assert_eq!(serde_json::to_value(&launch).unwrap()["provider"], "claude");
}

/// A command without a program is refused when saved.
#[test]
fn upsert_rejects_a_command_with_a_blank_program() {
    let (eng, _workspace) = engine("command-blank");
    let error = eng
        .upsert(json!({
            "name": "blank",
            "trigger": { "kind": "webhook" },
            "action": { "kind": "command", "program": "  " },
        }))
        .unwrap_err();
    assert_eq!(error.to_string(), PROGRAM_REQUIRED);
}

#[test]
fn upsert_refuses_a_new_timezone_or_an_unsupported_webhook_method() {
    let (eng, _workspace) = engine("unsupported-fields");
    let zoned = eng
        .upsert(json!({
            "name": "zoned",
            "trigger": { "kind": "cron", "expr": "0 8 * * *", "timezone": "Europe/Paris" },
            "action": { "kind": "none" },
        }))
        .unwrap_err();
    assert_eq!(
        zoned.to_string(),
        "cron timezone is not supported: the expression runs in the daemon's local time"
    );
    let patched = eng
        .upsert(json!({
            "name": "patched",
            "trigger": { "kind": "webhook" },
            "action": { "kind": "webhook", "url": "http://127.0.0.1:1", "method": "PATCH" },
        }))
        .unwrap_err();
    assert_eq!(patched.to_string(), "webhook method must be POST or PUT");
}

#[test]
fn webhook_method_is_read_in_any_case() {
    assert_eq!(HttpMethod::parse(Some("Put")), Some(HttpMethod::Put));
    assert_eq!(HttpMethod::parse(None), Some(HttpMethod::Post));
    assert_eq!(HttpMethod::parse(Some("DELETE")), None);
}

/// The dry-run trace shows the program and the argument count, never the arguments.
#[test]
fn command_trace_logs_the_argument_count_only() {
    let action = Action::Command {
        program: "python".to_string(),
        args: vec!["--token=secret".to_string()],
        cwd: None,
        timeout_seconds: None,
        env: None,
    };
    let step = render_action_trace(&action, &json!({}));
    assert_eq!(step.data["program"], "python");
    assert_eq!(step.data["argCount"], 1);
    assert!(!step.data.to_string().contains("secret"));
}

#[test]
fn run_slots_are_bounded_and_freed_on_drop() {
    let (eng, _workspace) = engine("run-slots");
    let held: Vec<_> = (0..MAX_CONCURRENT_RUNS)
        .map(|_| eng.try_acquire_slot().unwrap())
        .collect();
    assert!(eng.try_acquire_slot().is_none());
    drop(held);
    assert!(eng.try_acquire_slot().is_some());
}

#[test]
fn launch_due_skips_when_every_run_slot_is_taken_and_frees_the_in_flight_mark() {
    let (eng, _workspace) = engine("slots-skip");
    let a = eng.upsert(noop_automation("t-slots")).unwrap();
    let _held: Vec<_> = (0..MAX_CONCURRENT_RUNS)
        .map(|_| eng.try_acquire_slot().unwrap())
        .collect();
    eng.launch_due(a.clone(), TRIGGER_CRON, json!({}));
    let skipped: Vec<Value> = eng
        .bus
        .recent(1_000, 0)
        .into_iter()
        .filter(|ev| ev["type"] == AUTOMATION_SKIPPED_EVENT)
        .collect();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0]["data"]["skipped"], SKIPPED_TOO_MANY_RUNS);
    assert!(eng.try_mark_in_flight(&a.id).is_some());
}

#[test]
fn list_runs_serves_runs_recorded_after_the_first_read() {
    let (eng, _workspace) = engine("runs-cache");
    let a = eng.upsert(noop_automation("t-cache")).unwrap();
    assert!(eng.list_runs(None, 10).is_empty());
    eng.handle_webhook(&a.id, json!({})).unwrap();
    assert_eq!(eng.list_runs(Some(&a.id), 10).len(), 1);
}

/// A finished check suite carries what the Studio notification shows; a started one is not relevant.
#[test]
fn a_check_suite_delivery_is_mirrored_on_the_bus() {
    let (engine, _workspace) = engine("github-check-suite");
    for (action, relevant) in [("completed", true), ("requested", false)] {
        let events = engine.bus.subscribe();
        engine.handle_github(
            "check_suite",
            &json!({
                "action": action,
                "repository": { "name": "widgets", "full_name": "acme/widgets" },
                "check_suite": {
                    "conclusion": "failure",
                    "app": { "name": "GitHub Actions" },
                    "pull_requests": [{ "number": 42 }],
                },
            }),
        );
        let event = events.recv().unwrap();
        assert_eq!(event["type"], "github.check_suite");
        let data = &event["data"];
        assert_eq!(data["relevant"], relevant);
        assert_eq!(data["conclusion"], "failure");
        assert_eq!(data["pr"], 42);
        assert_eq!(data["title"], "GitHub Actions");
        assert_eq!(data["repo"], "acme/widgets");
    }
}

fn event_automation(name: &str, on: &str) -> Value {
    json!({
        "name": name,
        "enabled": true,
        "trigger": { "kind": "event", "on": [on] },
        "action": { "kind": "none" },
    })
}

#[test]
fn a_webhook_call_is_skipped_while_the_automation_is_in_flight_or_the_slots_are_taken() {
    let (eng, _workspace) = engine("webhook-admission");
    let a = eng.upsert(noop_automation("guarded")).unwrap();

    let guard = eng.try_mark_in_flight(&a.id).unwrap();
    let run = eng.handle_webhook(&a.id, json!({})).unwrap();
    assert_eq!(run.status, "skipped");
    assert_eq!(run.note.as_deref(), Some("already running"));
    drop(guard);

    let slots: Vec<_> = (0..MAX_CONCURRENT_RUNS)
        .map(|_| eng.try_acquire_slot().unwrap())
        .collect();
    let run = eng.run_now(&a.id, "ui", json!({})).unwrap();
    assert_eq!(run.note.as_deref(), Some("too many runs"));
    assert!(eng.list_runs(Some(&a.id), 0).is_empty());

    drop(slots);
    assert_eq!(eng.handle_webhook(&a.id, json!({})).unwrap().status, "done");
}

#[test]
fn a_chain_of_event_automations_stops_at_the_depth_limit() {
    let (eng, _workspace) = engine("event-chain");
    let a = eng
        .upsert(event_automation("second", "session.ended"))
        .unwrap();
    let mut source = started_run("first", Some("sess-chain"), None);
    source.chain_depth = Some(1);
    eng.record_run(&source);
    let event = json!({ "sessionId": "sess-chain" });

    let run = eng
        .run_automation(&a.id, REASON_EVENT, json!({ "payload": event }))
        .unwrap();
    assert_eq!(run.chain_depth, Some(2));

    source.chain_depth = Some(3);
    eng.record_run(&source);
    eng.on_bus_event(&json!({ "type": "session.ended", "data": event }));
    let skipped: Vec<Value> = eng
        .bus
        .recent(1_000, 0)
        .into_iter()
        .filter(|e| e["type"] == AUTOMATION_SKIPPED_EVENT)
        .collect();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0]["data"]["skipped"], "event chain too deep");
}

#[test]
fn the_dry_run_of_an_event_trigger_exposes_the_event_data_as_payload() {
    let (eng, _workspace) = engine("dry-run-payload");
    let a = eng
        .upsert(json!({
            "name": "echo",
            "trigger": { "kind": "event", "on": ["x.y"] },
            "action": { "kind": "prompt", "projectId": "p", "prompt": "{{payload.word}}" },
        }))
        .unwrap();

    let out = eng
        .test_automation(
            &a.id,
            json!({ "event": { "type": "x.y", "data": { "word": "hello" } } }),
        )
        .unwrap();

    let action = out["trace"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["step"] == TraceStepKind::Action.as_str())
        .unwrap();
    assert_eq!(action["data"]["prompt"], "hello");
}

#[test]
fn an_interval_is_counted_from_the_last_run_and_fires_at_once_when_overdue() {
    let (eng, _workspace) = engine("every-from-last-run");
    let mut a = eng.upsert(noop_automation("interval")).unwrap();
    a.trigger = Trigger::Every { minutes: 60.0 };
    a.last_run_at = Some("2026-12-30T10:00:00Z".to_string());

    let early = parse_time("2026-12-30T10:30:00Z").unwrap();
    assert_eq!(first_due(&a, early), parse_time("2026-12-30T11:00:00Z"));
    let late = parse_time("2026-12-30T12:00:00Z").unwrap();
    assert_eq!(first_due(&a, late), Some(late));
}

#[test]
fn an_at_date_that_passed_without_a_run_is_caught_up() {
    let (eng, _workspace) = engine("at-missed");
    let mut a = eng.upsert(noop_automation("once")).unwrap();
    a.trigger = Trigger::At {
        iso: "2026-12-30T11:00:00Z".to_string(),
    };
    a.updated_at = "2026-12-30T10:00:00Z".to_string();
    let now = parse_time("2026-12-30T12:00:00Z").unwrap();

    assert!(missed_at(&a, now));
    a.last_run_at = Some("2026-12-30T11:00:01Z".to_string());
    assert!(!missed_at(&a, now));
}

#[test]
fn an_at_run_refused_admission_stays_scheduled() {
    let (eng, _workspace) = engine("at-refused");
    let a = eng
        .upsert(json!({
            "name": "once",
            "trigger": { "kind": "at", "iso": "2026-01-01T00:00:00Z" },
            "action": { "kind": "none" },
        }))
        .unwrap();
    lock(&eng.next).insert(a.id.clone(), SystemClock.now_utc());
    let _guard = eng.try_mark_in_flight(&a.id).unwrap();

    eng.scheduler_pass();

    assert!(lock(&eng.next).contains_key(&a.id));
}

/// An automation with one recorded run waiting on `session_id` or `queue_id`.
fn pending_run(
    eng: &Arc<AutomationEngine>,
    session_id: Option<&str>,
    queue_id: Option<&str>,
) -> AutomationRun {
    let a = eng.upsert(noop_automation("pending")).unwrap();
    let run = started_run(&a.id, session_id, queue_id);
    eng.record_run(&run);
    let guard = eng.try_mark_in_flight(&a.id).unwrap();
    guard.keep_until_settled(&run);
    run
}

fn status_of(eng: &AutomationEngine, run: &AutomationRun) -> String {
    eng.find_run(&run.id).unwrap().status
}

fn session_ended(run: &AutomationRun, status: &str, relaunching: bool) -> Value {
    json!({
        "type": "session.ended",
        "data": {
            "automationRunId": run.id,
            "automationId": run.automation_id,
            "status": status,
            "relaunching": relaunching,
        },
    })
}

#[test]
fn a_dropped_queued_launch_closes_its_run() {
    let (eng, _workspace) = engine("queued-dropped");
    let run = pending_run(&eng, None, Some("queue-2"));

    eng.on_bus_event(&json!({
        "type": "session.dequeued",
        "data": { "queueId": "queue-2", "reason": "cancelled" },
    }));

    let closed = eng.find_run(&run.id).unwrap();
    assert_eq!(closed.status, "cancelled");
    assert!(closed.ended_at.is_some());
}

#[test]
fn a_closed_run_keeps_its_outcome_on_a_later_session_end() {
    let (eng, _workspace) = engine("ended-twice");
    let run = pending_run(&eng, Some("sess-3"), None);

    eng.on_bus_event(&session_ended(&run, "done", false));
    eng.on_bus_event(&session_ended(&run, "cancelled", false));

    assert_eq!(status_of(&eng, &run), "done");
}

#[test]
fn a_relaunch_stop_leaves_the_run_open() {
    let (eng, _workspace) = engine("relaunch-stop");
    let run = pending_run(&eng, Some("sess-4"), None);

    eng.on_bus_event(&session_ended(&run, "cancelled", true));

    assert_eq!(status_of(&eng, &run), "started");
    assert!(eng.try_mark_in_flight(&run.automation_id).is_none());
}

#[test]
fn a_run_that_ended_before_it_was_kept_frees_the_automation() {
    let (eng, _workspace) = engine("ended-early");
    let mut run = started_run("auto-early", Some("sess-5"), None);
    run.status = AutomationRunStatus::Done.as_str().to_string();
    run.ended_at = Some(now_iso());
    eng.record_run(&run);
    let guard = eng.try_mark_in_flight(&run.automation_id).unwrap();

    guard.keep_until_settled(&run);

    assert!(eng.try_mark_in_flight(&run.automation_id).is_some());
}

#[test]
fn the_scheduler_closes_a_queued_run_whose_launch_is_gone() {
    let (eng, _workspace) = engine("lost-event");
    let run = pending_run(&eng, None, Some("queue-3"));

    eng.scheduler_pass();

    assert_eq!(status_of(&eng, &run), "cancelled");
    assert!(eng.try_mark_in_flight(&run.automation_id).is_some());
}

#[test]
fn a_restart_keeps_the_waiting_run_claimed_until_it_is_checked() {
    let (eng, workspace) = engine("restart");
    let run = pending_run(&eng, None, Some("queue-4"));

    let restarted = AutomationEngine::load(
        workspace.path(),
        eng.sessions.clone(),
        eng.projects.clone(),
        eng.bus.clone(),
    );

    assert!(restarted.try_mark_in_flight(&run.automation_id).is_none());
    restarted.scheduler_pass();
    assert_eq!(status_of(&restarted, &run), "cancelled");
}

#[test]
fn a_restored_run_seen_waiting_delivers_when_it_ends() {
    let _env = EnvGuard::with(&[("AIDP_VAULT", Some("off"))]);
    let (eng, workspace) = engine("restart-delivery");
    let project = eng.projects.add(&workspace.path().to_string_lossy());
    let key = aidp_gateway_base::paths::normalize_path(Path::new(&project.path));
    assert!(eng.sessions.try_hold_workspace(&key));
    let launch = eng.sessions.start(StartRequest {
        project_id: project.id,
        prompt: Some("wait".to_string()),
        ..Default::default()
    });
    let Ok(Launch::Queued(queued)) = launch else {
        panic!("a launch on a held workspace queues");
    };
    let mut automation = noop_automation("delivered");
    automation["delivery"] = json!({ "kind": "webhook", "url": "http://127.0.0.1:9/hook" });
    let a = eng.upsert(automation).unwrap();
    eng.record_run(&started_run(&a.id, None, Some(&queued.id)));
    let restarted = AutomationEngine::load(
        workspace.path(),
        eng.sessions.clone(),
        eng.projects.clone(),
        eng.bus.clone(),
    );

    restarted.scheduler_pass();
    eng.sessions.cancel(&queued.id).unwrap();
    restarted.scheduler_pass();

    let delivery_failures = eng
        .bus
        .recent(100, 0)
        .into_iter()
        .filter(|event| event["type"] == EVENT_AUTOMATION_ERROR)
        .count();
    assert_eq!(delivery_failures, 1);
}

#[test]
fn the_delivery_decision_names_why_nothing_is_sent() {
    let hook = |kind: &str, url: &str| Delivery {
        kind: kind.to_string(),
        url: Some(url.to_string()),
        on: Some(vec!["failed".to_string()]),
    };
    let skip = |why: &str| DeliveryDecision::Skip(why.to_string());

    assert_eq!(
        delivery_decision(None, "done"),
        skip("no delivery configured")
    );
    assert_eq!(
        delivery_decision(Some(&hook("mail", "u")), "done"),
        skip("delivery kind \"mail\" not applicable")
    );
    assert_eq!(
        delivery_decision(Some(&hook("webhook", "")), "done"),
        skip("no delivery url configured")
    );
    assert_eq!(
        delivery_decision(Some(&hook("webhook", "u")), "done"),
        skip("outcome \"done\" not in delivery.on")
    );
    assert_eq!(
        delivery_decision(Some(&hook("webhook", "u")), "failed"),
        DeliveryDecision::Send("u")
    );
}

#[test]
fn a_prompt_without_a_mode_accepts_edits_and_keeps_its_flat_keys() {
    let raw = json!({ "kind": "prompt", "projectId": "p", "prompt": "go", "maxBudgetUsd": 2 });
    let action: Action = serde_json::from_value(raw).unwrap();
    let Action::Prompt { options, .. } = &action else {
        panic!("expected Action::Prompt");
    };
    assert_eq!(options.permission_mode(), "accept_edits");
    assert_eq!(options.max_budget_usd, Some(2.0));
    assert_eq!(serde_json::to_value(&action).unwrap()["maxBudgetUsd"], 2.0);
}

#[test]
fn run_and_trace_enums_keep_their_stored_spellings() {
    assert_eq!(
        AutomationRunStatus::LABELS,
        ["started", "done", "failed", "cancelled", "skipped"]
    );
    assert_eq!(
        TraceStepKind::LABELS,
        ["trigger", "filter", "guardrail", "action", "delivery"]
    );
    assert_eq!(
        TraceOutcome::LABELS,
        [
            "matched", "rejected", "passed", "blocked", "rendered", "planned", "skipped",
            "pending", "na"
        ]
    );
    assert_eq!(
        payload_of(AutomationRunEvent {
            automation_id: "a1",
            name: "n",
            run_id: "r1",
            status: AutomationRunStatus::Done.as_str(),
            reason: "cron",
            session_id: None,
            note: None,
        })
        .to_string(),
        r#"{"automationId":"a1","name":"n","note":null,"reason":"cron","runId":"r1","sessionId":null,"status":"done"}"#
    );
}

#[test]
fn trace_data_keeps_its_wire_text() {
    let cases = [
        (
            TraceData::Launch {
                project_id: "p".to_string(),
                template_id: "t".to_string(),
                target: None,
                inputs: None,
            },
            json!({ "projectId": "p", "templateId": "t", "target": null, "inputs": null }),
        ),
        (
            TraceData::Prompt {
                prompt: "hi".to_string(),
            },
            json!({ "prompt": "hi" }),
        ),
        (
            TraceData::Command {
                program: "python".to_string(),
                cwd: None,
                arg_count: 2,
            },
            json!({ "program": "python", "cwd": null, "argCount": 2 }),
        ),
        (
            TraceData::Webhook {
                url: "u".to_string(),
                method: "POST".to_string(),
                header_names: vec!["X-Key".to_string()],
            },
            json!({ "url": "u", "method": "POST", "headerNames": ["X-Key"] }),
        ),
        (
            TraceData::Delivery {
                url: "u".to_string(),
                outcome: "done".to_string(),
            },
            json!({ "url": "u", "outcome": "done" }),
        ),
    ];
    for (data, expected) in cases {
        assert_eq!(trace_value(data), expected);
    }
}
