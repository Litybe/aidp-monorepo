use super::*;
use crate::native_runs::NativeDeps;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::budget_guard::AlwaysAllow;
use aidp_gateway_base::models::local_lock::LocalLock;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use serde::Serialize;

const BAD_REQUEST: u16 = 400;
const TEMPLATE_DEV: &str = "dev";
const PROJECT_ID: &str = "p";
const GHOST_PROJECT: &str = "ghost";
const RUNS_PATH: &str = "/api/runs";
const RELATIVE_WORKSPACE: &str = "worktree";
const OWN_VAULT: &str = "own-vault";
const CLIENT_REQUEST_ID: &str = "ada-native-91";
const UNSUPPORTED_MCP_DEFINITION: &str = "unsupported-definition";
const HOME_ENV: &str = "HOME";
const USERPROFILE_ENV: &str = "USERPROFILE";

const MISSING_MCP_CONFIGURATION: &str = "missing-runtime-configuration";

#[test]
fn an_unreadable_database_is_neither_an_empty_list_nor_a_missing_run() {
    let dir = tempfile::tempdir().unwrap();
    let state_dir = dir.path().join("broken");
    std::fs::write(&state_dir, "not a directory").unwrap();
    let manager = manager_over(dir.path(), &state_dir);
    for path in [RUNS_PATH.to_string(), format!("{RUNS_PATH}/gone")] {
        let reply = handle(&manager, &Method::Get, &path, &Value::Null).unwrap();
        assert_eq!(reply.status, INTERNAL, "{path}");
    }
}

#[test]
fn unavailable_mcp_configuration_is_rejected_without_creating_a_run() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let body = serde_json::to_value(&StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
            mcp_config_id: Some(MISSING_MCP_CONFIGURATION.to_string()),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    let reply = handle(&manager, &Method::Post, RUNS_PATH, &body).unwrap();
    assert_eq!(reply.status, BAD_REQUEST);
    assert!(manager.list().is_empty());
}

#[test]
fn unsupported_mcp_definitions_are_rejected_without_creating_a_run() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let body = serde_json::to_value(&StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
            mcp_servers: Some(vec![Value::String(UNSUPPORTED_MCP_DEFINITION.to_string())]),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    let reply = handle(&manager, &Method::Post, RUNS_PATH, &body).unwrap();
    assert_eq!(reply.status, BAD_REQUEST);
    assert!(manager.list().is_empty());
}

#[test]
fn client_request_identity_and_permission_survive_request_parsing() {
    let body = serde_json::to_value(&StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        client_request_id: Some(CLIENT_REQUEST_ID.to_string()),
        permission_mode: Some(
            aidp_agents::models::enums::permission_mode::PermissionMode::DontAsk
                .as_wire_str()
                .to_string(),
        ),
        ..Default::default()
    })
    .unwrap();
    let request = parse_request(&body).unwrap();
    assert_eq!(
        request.client_request_id.as_deref(),
        Some(CLIENT_REQUEST_ID)
    );
    assert_eq!(
        request.permission_mode.as_deref(),
        Some(aidp_agents::models::enums::permission_mode::PermissionMode::DontAsk.as_wire_str())
    );
}

#[test]
fn blank_client_request_identity_is_rejected() {
    let body = serde_json::to_value(&StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        client_request_id: Some(String::new()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        call(Method::Post, RUNS_PATH, body).unwrap().status,
        BAD_REQUEST
    );
}

/// Body whose `inputs` has the wrong type.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WrongShapeBody {
    template_id: String,
    inputs: i32,
}

fn body_of(project_id: &str, template_id: &str) -> Value {
    serde_json::to_value(&StartNativeRun {
        project_id: project_id.to_string(),
        template_id: template_id.to_string(),
        ..StartNativeRun::default()
    })
    .unwrap()
}

const NOT_FOUND: u16 = 404;
const CONFLICT: u16 = 409;
const INTERNAL: u16 = 500;

fn manager(dir: &std::path::Path) -> Arc<NativeRunManager> {
    manager_over(dir, dir)
}

fn manager_over(dir: &std::path::Path, state_dir: &std::path::Path) -> Arc<NativeRunManager> {
    let _environment = aidp_testkit::env_guard::EnvGuard::with(&[
        (HOME_ENV, Some(dir.to_str().unwrap())),
        (USERPROFILE_ENV, Some(dir.to_str().unwrap())),
        (
            aidp_util::env::VAULT_ENV,
            Some(aidp_core::vault::VAULT_DISABLED),
        ),
    ]);
    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(dir));
    let sessions = SessionManager::load_with_runner(
        dir,
        bus.clone(),
        projects.clone(),
        Arc::new(aidp_testkit::fake_git::FakeGit::new()),
    );
    NativeRunManager::new(NativeDeps::new(
        sessions,
        projects,
        bus,
        Arc::new(AlwaysAllow),
        Arc::new(LocalLock::default()),
        state_dir,
        None,
    ))
}

fn call(method: Method, path: &str, body: Value) -> Option<FlowReply> {
    let dir = tempfile::tempdir().unwrap();
    handle(&manager(dir.path()), &method, path, &body)
}

#[test]
fn body_without_project_is_a_bad_request() {
    let reply = call(Method::Post, RUNS_PATH, body_of("", TEMPLATE_DEV)).unwrap();
    assert_eq!(reply.status, BAD_REQUEST);
}

#[test]
fn body_without_template_is_a_bad_request() {
    let reply = call(Method::Post, RUNS_PATH, body_of(PROJECT_ID, "")).unwrap();
    assert_eq!(reply.status, BAD_REQUEST);
}

#[test]
fn body_of_the_wrong_shape_is_a_bad_request() {
    let body = serde_json::to_value(&WrongShapeBody {
        template_id: "t".to_string(),
        inputs: 3,
    })
    .unwrap();
    assert_eq!(
        call(Method::Post, RUNS_PATH, body).unwrap().status,
        BAD_REQUEST
    );
}

#[test]
fn unknown_project_is_not_found() {
    let body = body_of(GHOST_PROJECT, TEMPLATE_DEV);
    assert_eq!(
        call(Method::Post, RUNS_PATH, body).unwrap().status,
        NOT_FOUND
    );
}

#[test]
fn unknown_run_is_not_found() {
    let read = call(Method::Get, "/api/runs/nope", Value::Null).unwrap();
    assert_eq!(read.status, NOT_FOUND);
    let cancel = call(Method::Post, "/api/runs/nope/cancel", Value::Null).unwrap();
    assert_eq!(cancel.status, NOT_FOUND);
}

#[test]
fn conflicting_transition_maps_to_409() {
    let error = super::super::conflict("run r is not paused".to_string());
    assert_eq!(error_reply(&error).status, CONFLICT);
}

#[test]
fn other_paths_and_verbs_are_not_handled() {
    assert!(call(Method::Get, "/api/flows", Value::Null).is_none());
    assert!(call(Method::Post, "/api/runs/r/stages/s/explode", Value::Null).is_none());
}

#[test]
fn a_relative_workspace_is_a_bad_request() {
    let body = serde_json::to_value(&StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        workspace: Some(std::path::PathBuf::from(RELATIVE_WORKSPACE)),
        ..StartNativeRun::default()
    })
    .unwrap();
    let reply = call(Method::Post, RUNS_PATH, body).unwrap();
    assert_eq!(reply.status, BAD_REQUEST);
}

/// The vault choice of a launch survives the trip through the request body.
#[test]
fn the_vault_choice_of_a_launch_reaches_the_run_request() {
    let own_vault = std::env::temp_dir().join(OWN_VAULT);
    let launch = StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        vault: Some(own_vault.clone()),
        no_vault: true,
        ..StartNativeRun::default()
    };

    let request = parse_request(&serde_json::to_value(&launch).unwrap()).unwrap();

    assert_eq!(request.vault, Some(own_vault));
    assert!(request.no_vault);
}

/// A body that says nothing about the vault leaves the choice to the daemon.
#[test]
fn a_body_without_a_vault_choice_leaves_it_to_the_daemon() {
    let request = parse_request(&body_of(PROJECT_ID, TEMPLATE_DEV)).unwrap();

    assert_eq!(request.vault, None);
    assert!(!request.no_vault);
}

/// A headless launch stays headless through the request body and the persisted run request.
#[test]
fn a_headless_launch_survives_parsing_and_persistence() {
    let launch = StartNativeRun {
        project_id: PROJECT_ID.to_string(),
        template_id: TEMPLATE_DEV.to_string(),
        headless: true,
        ..StartNativeRun::default()
    };

    let request = parse_request(&serde_json::to_value(&launch).unwrap()).unwrap();
    let persisted: StartNativeRun =
        serde_json::from_value(serde_json::to_value(&request).unwrap()).unwrap();

    assert!(request.headless);
    assert!(persisted.headless);
    assert!(
        !parse_request(&body_of(PROJECT_ID, TEMPLATE_DEV))
            .unwrap()
            .headless
    );
}

/// A client cannot pass itself off as the daemon: its origin, ticket and executor are ignored.
#[test]
fn a_body_cannot_set_the_fields_of_the_daemon() {
    let mut body = body_of(PROJECT_ID, TEMPLATE_DEV);
    body["ticket"] = "LOC-1".into();
    body["agentExecutor"] = serde_json::to_value(
        aidp_gateway_base::models::enums::agent_executor::AgentExecutor::External,
    )
    .unwrap();
    let request = parse_request(&body).unwrap();
    assert_eq!(request.ticket, None);
    assert!(request.agent_executor.is_internal());
    assert!(request.origin.is_none());
}

fn seeded_run(
    manager: &NativeRunManager,
    dir: &std::path::Path,
    run_id: &str,
    started_at: &str,
) -> crate::native_runs::state::RunStore {
    let state = aidp_core::models::run_state::RunState {
        run_id: run_id.into(),
        pipeline_id: TEMPLATE_DEV.into(),
        workspace_root: dir.join("workspace"),
        run_dir: dir.join("run").join(run_id),
        started_at: started_at.into(),
        repo: Some("repo".into()),
        plan: vec![vec!["plan".into()], vec!["build".into()]],
        stages: ["plan", "build"]
            .map(|name| aidp_core::models::run_state::StageState {
                name: name.into(),
                ..Default::default()
            })
            .to_vec(),
        ..Default::default()
    };
    let request = aidp_gateway_base::models::native_run_start::StartNativeRun {
        project_id: PROJECT_ID.into(),
        template_id: TEMPLATE_DEV.into(),
        target: Some("LOC-1".into()),
        inputs: [("prompt".to_string(), serde_json::json!("launch text"))].into(),
        ..Default::default()
    };
    let workspace = state.workspace_root.clone();
    crate::native_runs::state::RunStore::create_in(
        manager.deps().database().unwrap(),
        state,
        &request,
        workspace,
    )
    .unwrap()
}

#[test]
fn the_run_listings_and_the_detail_answer_with_the_views_the_stores_hold() {
    use crate::models::enums::RunMachineEvent;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let old = seeded_run(
        &manager,
        dir.path(),
        "20260101-000000-aaaa",
        "2026-01-01T00:00:00Z",
    );
    let open = seeded_run(
        &manager,
        dir.path(),
        "20260102-000000-bbbb",
        "2026-01-02T00:00:00Z",
    );
    let cancelled = seeded_run(
        &manager,
        dir.path(),
        "20260103-000000-cccc",
        "2026-01-03T00:00:00Z",
    );
    old.begin("plan").unwrap();
    old.transition(RunMachineEvent::Started, None).unwrap();
    open.transition(RunMachineEvent::Started, None).unwrap();
    open.begin("plan").unwrap();
    cancelled
        .transition(RunMachineEvent::Cancelled, Some("stopped".into()))
        .unwrap();
    let expected: Vec<Value> = [&cancelled, &open, &old]
        .iter()
        .map(|store| serde_json::to_value(store.view()).unwrap())
        .collect();

    let listed = handle(&manager, &Method::Get, RUNS_PATH, &Value::Null).unwrap();
    assert_eq!(listed.body["entries"], Value::Array(expected.clone()));
    for view in &expected {
        let path = format!("{RUNS_PATH}/{}", view["runId"].as_str().unwrap());
        let read = handle(&manager, &Method::Get, &path, &Value::Null).unwrap();
        assert_eq!(&read.body, view);
        assert_eq!(read.body["request"]["inputs"]["prompt"], "launch text");
    }
    let unsettled = manager.list_unsettled();
    let open_ids: Vec<&str> = unsettled
        .open
        .iter()
        .map(|view| view.run_id.as_str())
        .collect();
    assert_eq!(open_ids, ["20260102-000000-bbbb", "20260101-000000-aaaa"]);
    let settled: Vec<Value> = unsettled
        .newly_settled
        .iter()
        .map(|view| serde_json::to_value(view).unwrap())
        .collect();
    assert_eq!(settled, vec![expected[0].clone()]);
}

#[test]
fn the_run_listings_and_the_detail_do_not_read_the_stored_state_document() {
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let first = seeded_run(
        &manager,
        dir.path(),
        "20260101-000000-aaaa",
        "2026-01-01T00:00:00Z",
    );
    seeded_run(
        &manager,
        dir.path(),
        "20260102-000000-bbbb",
        "2026-01-02T00:00:00Z",
    );
    let expected = serde_json::to_value(first.view()).unwrap();
    manager
        .deps()
        .database()
        .unwrap()
        .write(|transaction| Ok(transaction.execute("UPDATE runs SET data = 'unreadable'", [])?))
        .unwrap();

    assert_eq!(manager.list().len(), 2);
    assert_eq!(manager.list_unsettled().open.len(), 2);
    let read = handle(
        &manager,
        &Method::Get,
        "/api/runs/20260101-000000-aaaa",
        &Value::Null,
    )
    .unwrap();
    assert_eq!(read.body, expected);
}

const OLD_MS: i64 = 100 * 24 * 60 * 60 * 1000;
const SELECT_RUN_STATE_DOC: &str = "SELECT data, native FROM runs WHERE run_id = ?1";

#[test]
fn an_old_final_run_keeps_its_summary_and_refuses_every_action_that_needs_its_detail() {
    use crate::models::enums::RunMachineEvent;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager(dir.path());
    let old = seeded_run(
        &manager,
        dir.path(),
        "20260101-000000-aaaa",
        "2026-01-01T00:00:00Z",
    );
    let recent = seeded_run(
        &manager,
        dir.path(),
        "20260102-000000-bbbb",
        "2026-01-02T00:00:00Z",
    );
    let paused = seeded_run(
        &manager,
        dir.path(),
        "20260103-000000-cccc",
        "2026-01-03T00:00:00Z",
    );
    old.transition(RunMachineEvent::Cancelled, Some("stopped".into()))
        .unwrap();
    recent.transition(RunMachineEvent::Cancelled, None).unwrap();
    paused.transition(RunMachineEvent::Started, None).unwrap();
    paused
        .transition(RunMachineEvent::Halted, Some("stuck".into()))
        .unwrap();
    let old_dir = old.run_dir();
    std::fs::create_dir_all(old_dir.join("agent-jobs")).unwrap();
    std::fs::write(old_dir.join("agent-jobs").join("job.json"), "{}").unwrap();
    std::fs::create_dir_all(old_dir.join("plan")).unwrap();
    std::fs::write(old_dir.join("plan").join("report.md"), "kept").unwrap();
    let recent_view = serde_json::to_value(recent.view()).unwrap();
    let paused_view = serde_json::to_value(paused.view()).unwrap();
    let database = manager.deps().database().unwrap();
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET ended_at_ms = ended_at_ms - ?1 WHERE run_id IN (?2, ?3)",
                rusqlite::params![OLD_MS, "20260101-000000-aaaa", "20260103-000000-cccc"],
            )?;
            for (key, imported_at_ms) in [("old", 1_i64), ("new", i64::MAX)] {
                transaction.execute(
                    "INSERT INTO legacy_documents (kind, key, name, text, imported_at_ms) VALUES ('run', ?1, 'run-state.json', '{}', ?2)",
                    rusqlite::params![key, imported_at_ms],
                )?;
            }
            Ok(())
        })
        .unwrap();

    manager.purge_old_details();

    let legacy_left: Vec<String> = database
        .read(|connection| {
            let mut select = connection.prepare("SELECT key FROM legacy_documents")?;
            let rows = select.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    assert_eq!(legacy_left, ["new"]);

    let read = |run_id: &str| {
        handle(
            &manager,
            &Method::Get,
            &format!("{RUNS_PATH}/{run_id}"),
            &Value::Null,
        )
        .unwrap()
    };
    let purged = read("20260101-000000-aaaa");
    assert_eq!(purged.body["detailPurged"], true);
    assert_eq!(purged.body["status"], "cancelled");
    assert_eq!(purged.body["reason"], "stopped");
    assert_eq!(purged.body["stages"].as_array().unwrap().len(), 2);
    assert_eq!(read("20260102-000000-bbbb").body, recent_view);
    assert_eq!(read("20260103-000000-cccc").body, paused_view);
    let listed = handle(&manager, &Method::Get, RUNS_PATH, &Value::Null).unwrap();
    let flags: Vec<bool> = listed.body["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["detailPurged"] == true)
        .collect();
    assert_eq!(flags, [false, false, true]);
    assert!(!old_dir.join("agent-jobs").exists());
    assert_eq!(
        std::fs::read_to_string(old_dir.join("plan").join("report.md")).unwrap(),
        "kept"
    );

    for path in [
        "/api/runs/20260101-000000-aaaa/cancel",
        "/api/runs/20260101-000000-aaaa/stages/plan/retry",
        "/api/runs/20260101-000000-aaaa/stages/plan/skip",
        "/api/runs/20260101-000000-aaaa/stages/plan/approve",
    ] {
        let refused = handle(&manager, &Method::Post, path, &Value::Null).unwrap();
        assert_eq!(refused.status, CONFLICT, "{path}");
        assert!(
            refused.body["error"].as_str().unwrap().contains("purged"),
            "{path}"
        );
    }
    let (data, native): (String, String) = database
        .read(|connection| {
            Ok(
                connection.query_row(SELECT_RUN_STATE_DOC, ["20260101-000000-aaaa"], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?,
            )
        })
        .unwrap();
    assert!(!native.contains("launch text") && !data.contains("launch text"));
}
