//! A provider entry declaring the antigravity runner launches sessions on the Antigravity CLI (`agy`): its argv, its
//! environment, the prompt on stdin, the session record, the follow-ups and the failure paths.

use super::common_scripted::provider_stack::{ScriptedCli, Stack};
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::ProvidersConfig;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::{launch::Launch, start_request::StartRequest};
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::{env_guard::EnvGuard, temp_workspace::TempWorkspace};

const PROVIDERS: &str = include_str!("fixtures/antigravity_provider/providers.json");
const PROVIDERS_UNENFORCED: &str =
    include_str!("fixtures/antigravity_provider/providers_unenforced.json");
const COMPLETED: &str =
    include_str!("../../aidp-provider-antigravity/tests/fixtures/antigravity/success.jsonl");
const RESULT_ERROR: &str =
    include_str!("../../aidp-provider-antigravity/tests/fixtures/antigravity/result_error.jsonl");
const ANTIGRAVITY_PROVIDER: &str = "antigravity";
const ANTIGRAVITY_BIN_ENV: &str = "AIDP_ANTIGRAVITY_BIN";
const ANTIGRAVITY_BINARY: &str = "agy-stub";
const AUTONOMOUS_RULE: &str = "autonomous deny list";
const ENV_KEY: &str = "AIDP_TEST_MARK";
const ENV_VALUE: &str = "1";
const MAPPED_MODEL: &str = "gemini-helium-high";
const SKIP_PERMISSIONS_FLAG: &str = "--dangerously-skip-permissions";
const PROVIDER_SESSION_ID: &str = "716833ae-b39c-400d-a19e-0272241e010f";
const PROMPT: &str = "hello from the antigravity test";
const FOLLOW_UP: &str = "and the folders?";
const FAILED_EXIT_CODE: i32 = 1;
const EXIT_MESSAGE: &str = "Antigravity CLI exited with code 1";
const ERROR_MESSAGE_START: &str = "invalid model selection";
const PROJECT_DIRECTORY: &str = "project";

const CLI: ScriptedCli = ScriptedCli {
    provider: ANTIGRAVITY_PROVIDER,
    binary_env: ANTIGRAVITY_BIN_ENV,
    binary: ANTIGRAVITY_BINARY,
    prompt: PROMPT,
};

/// Port of THEIRS `antigravity_runner_launches_the_antigravity_cli_and_the_session_completes`.
#[test]
fn antigravity_runner_launches_the_antigravity_cli_and_the_session_completes() {
    let stack = Stack::new(
        &CLI,
        "antigravity_launch",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_to_end();
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.provider.as_deref(), Some(ANTIGRAVITY_PROVIDER));
    assert_eq!(
        session.provider_session_id.as_deref(),
        Some(PROVIDER_SESSION_ID)
    );
    assert_eq!(session.turns, 1);
    assert!(session
        .last_text
        .as_deref()
        .is_some_and(|text| text.starts_with("done")));
    let usage = session.usage.expect("the result carries usage");
    assert_eq!(
        (usage.input, usage.output, usage.cache_read),
        (13292, 99, 9016)
    );
    assert_eq!(session.cost_usd, None);

    let processes = stack.runner.specs();
    assert_eq!(processes.len(), 1);
    assert_eq!(processes[0].program, stack.binary.to_string_lossy());
    assert!(processes[0].exact_program && processes[0].owned_process_group);
    assert_eq!(
        processes[0].args,
        [
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--disable-slash-commands",
            "--dangerously-skip-permissions",
            "--model",
            MAPPED_MODEL,
            "-p="
        ]
    );
    assert_eq!(
        processes[0].envs.get(ENV_KEY).map(String::as_str),
        Some(ENV_VALUE)
    );
    assert!(processes[0].piped_stdin);
    let prompt = String::from_utf8(stack.runner.stdin.0.lock().unwrap().clone()).unwrap();
    assert!(prompt.contains(PROMPT), "{prompt}");
}

/// Port of THEIRS `session_events_show_text_tools_and_the_turn_end`.
#[test]
fn session_events_show_text_tools_and_the_turn_end() {
    let stack = Stack::new(
        &CLI,
        "antigravity_events",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_to_end();
    let kinds = stack.event_kinds(&session.id);
    for kind in [
        SessionEventKind::Text,
        SessionEventKind::ToolUse,
        SessionEventKind::ToolResult,
        SessionEventKind::TurnEnd,
    ] {
        assert!(
            kinds.iter().any(|known| known == kind.as_str()),
            "{kind:?}: {kinds:?}"
        );
    }
}

/// Port of THEIRS `a_result_with_status_error_fails_the_session_with_the_message`.
#[test]
fn a_result_with_status_error_fails_the_session_with_the_message() {
    let stack = Stack::new(
        &CLI,
        "antigravity_result_error",
        PROVIDERS,
        ScriptedRunner::spawn_only(RESULT_ERROR),
    );
    let session = stack.run_to_end();
    assert_eq!(session.status, SessionStatus::Failed);
    assert!(session
        .last_text
        .as_deref()
        .is_some_and(|text| text.starts_with(ERROR_MESSAGE_START)));
}

/// Port of THEIRS `a_bare_failed_exit_fails_the_session_with_its_code`.
#[test]
fn a_bare_failed_exit_fails_the_session_with_its_code() {
    let runner = ScriptedRunner::spawn_only("").exiting(FAILED_EXIT_CODE);
    let stack = Stack::new(&CLI, "antigravity_exit", PROVIDERS, runner);
    let session = stack.run_to_end();
    assert_eq!(session.status, SessionStatus::Failed);
    assert_eq!(session.exit_code, Some(FAILED_EXIT_CODE));
    assert!(
        session
            .last_text
            .as_deref()
            .is_some_and(|text| text.starts_with(EXIT_MESSAGE)),
        "{:?}",
        session.last_text
    );
}

/// New: an autonomous launch is never refused (agy always skips permissions), and the deny list
/// it cannot enforce is recorded as a session warning.
#[test]
fn an_autonomous_launch_runs_and_records_the_rules_it_does_not_enforce() {
    let stack = Stack::new(
        &CLI,
        "antigravity_autonomous",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_request_to_end(stack.autonomous_request());
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(stack.runner.specs().len(), 1);
    assert_eq!(session.warnings.len(), 1, "{:?}", session.warnings);
    assert!(session.warnings[0].contains(AUTONOMOUS_RULE));
}

/// New: a UI session stays running between two turns, a reply starts a new process that resumes the
/// provider session, turns and usage accumulate on the one record, and a cancel ends it.
#[test]
fn an_interactive_session_continues_through_the_provider_session_id() {
    let stack = Stack::new(
        &CLI,
        "antigravity_follow_up",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let Launch::Started(record) = stack
        .manager
        .start(StartRequest {
            auto_close: Some(false),
            ..stack.request()
        })
        .unwrap()
    else {
        panic!("session must start");
    };
    stack.wait_until(&record.id, |session| {
        session.turns == 1 && session.status == SessionStatus::Idle
    });
    stack
        .manager
        .reply(&record.id, &serde_json::json!({ "text": FOLLOW_UP }))
        .unwrap();
    let session = stack.wait_until(&record.id, |session| {
        session.turns == 2 && session.status == SessionStatus::Idle
    });
    assert_eq!(session.status, SessionStatus::Idle);
    let usage = session.usage.expect("usage accumulates");
    assert_eq!((usage.input, usage.output), (26584, 198));
    {
        let processes = stack.runner.specs();
        assert_eq!(processes.len(), 2);
        let resume = processes[1]
            .args
            .iter()
            .position(|argument| argument == "--conversation")
            .expect("the second process resumes");
        assert_eq!(processes[1].args[resume + 1], PROVIDER_SESSION_ID);
    }
    stack.manager.cancel(&record.id).unwrap();
    stack.wait_until(&record.id, |session| {
        session.status == SessionStatus::Cancelled
    });
}

/// New: a session resumed from a finished one starts its first process on `--conversation <id>`.
#[test]
fn a_resumed_session_passes_the_stored_provider_session_id() {
    let stack = Stack::new(
        &CLI,
        "antigravity_resume",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let parent = stack.run_to_end();
    assert_eq!(parent.status, SessionStatus::Done);
    let child = stack.run_request_to_end(StartRequest {
        resume_from: Some(parent.id.clone()),
        ..stack.request()
    });
    assert_eq!(child.status, SessionStatus::Done);
    let processes = stack.runner.specs();
    let args = &processes[processes.len() - 1].args;
    let resume = args
        .iter()
        .position(|argument| argument == "--conversation")
        .unwrap();
    assert_eq!(args[resume + 1], PROVIDER_SESSION_ID);
}

/// New: the executable a launch runs is the one the diagnostics probe.
#[test]
fn the_doctor_probes_the_executable_a_launch_runs() {
    let workspace = TempWorkspace::new("antigravity_executable");
    let shim = workspace.child("agy.exe");
    std::fs::write(&shim, "").unwrap();
    let _environment = EnvGuard::set(ANTIGRAVITY_BIN_ENV, shim.to_str().unwrap());
    let config = ProvidersConfig::from_config_json(&serde_json::json!({
        "providers": serde_json::from_str::<serde_json::Value>(PROVIDERS).unwrap()
    }))
    .unwrap();
    assert_eq!(
        aidp_gateway_sessions::builtin_providers::provider_executable(
            &config,
            ANTIGRAVITY_PROVIDER,
            "agy"
        ),
        Some(shim)
    );
}

/// New: a native stage launch (run origin, `rag` project, spend cap) is refused up front, with
/// no session record and no process, when the entry does not allow unenforced rules.
#[test]
fn a_stage_launch_with_a_budget_cap_is_refused_before_any_record_exists() {
    let stack = Stack::new(
        &CLI,
        "antigravity_stage_refused",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let error = stack
        .manager
        .start(stack.native_stage_request())
        .err()
        .expect("the launch is refused")
        .to_string();
    assert!(error.contains("max_budget_usd"), "{error}");
    assert!(stack.manager.list(None, None, 10).is_empty());
    assert!(stack.manager.queue_list(None).is_empty());
    assert!(stack.runner.specs().is_empty());
}

/// New: under the opt-in the same stage launch runs, and the rules it skips, the spend cap and
/// the dropped `rag` server, are warnings on the session record.
#[test]
fn a_stage_launch_records_every_skipped_rule_as_a_session_warning() {
    let stack = Stack::new(
        &CLI,
        "antigravity_stage_warned",
        PROVIDERS_UNENFORCED,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_request_to_end(stack.native_stage_request());
    assert_eq!(session.status, SessionStatus::Done);
    assert!(
        session
            .warnings
            .iter()
            .any(|warning| warning.contains("max_budget_usd")),
        "{:?}",
        session.warnings
    );
    assert!(
        session
            .warnings
            .iter()
            .any(|warning| warning.contains("`rag`")),
        "{:?}",
        session.warnings
    );
}

/// New: the `rag` server the gateway adds never makes Antigravity refuse a launch: it runs without the
/// server and says so; the allow rule of its tool is not an allowlist restriction either.
#[test]
fn a_rag_launch_runs_without_the_rag_server_and_warns() {
    let stack = Stack::new(
        &CLI,
        "antigravity_rag",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_request_to_end(StartRequest {
        rag_project: Some(PROJECT_DIRECTORY.to_string()),
        ..stack.request()
    });
    assert_eq!(session.status, SessionStatus::Done);
    assert_eq!(session.warnings.len(), 1, "{:?}", session.warnings);
    assert!(session.warnings[0].contains("`rag`"));
}

/// New: what the user asked for and Antigravity cannot take (`strict_mcp_config`) is refused before a
/// record or a queue row exists, even when the lane is busy and the launch would have been queued:
/// the full spec is validated, not a partial one.
#[test]
fn a_strict_mcp_launch_is_refused_before_it_is_queued() {
    let stack = Stack::new(
        &CLI,
        "antigravity_strict",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let Launch::Started(running) = stack
        .manager
        .start(StartRequest {
            auto_close: Some(false),
            ..stack.request()
        })
        .unwrap()
    else {
        panic!("the first session must start");
    };
    let error = stack
        .manager
        .start(StartRequest {
            limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
                strict_mcp_config: Some(true),
                ..Default::default()
            },
            ..stack.request()
        })
        .err()
        .expect("the launch is refused, not queued")
        .to_string();
    assert!(error.contains("MCP"), "{error}");
    assert!(stack.manager.queue_list(None).is_empty());
    assert_eq!(stack.manager.list(None, None, 10).len(), 1);
    stack.manager.cancel(&running.id).unwrap();
}

/// New: `auto` is not refused: agy always runs with permissions skipped, with no warning.
#[test]
fn the_auto_mode_runs_without_a_refusal_or_a_warning() {
    let stack = Stack::new(
        &CLI,
        "antigravity_auto",
        PROVIDERS,
        ScriptedRunner::spawn_only(COMPLETED),
    );
    let session = stack.run_request_to_end(StartRequest {
        permission_mode: Some("auto".to_string()),
        ..stack.request()
    });
    assert_eq!(session.status, SessionStatus::Done);
    assert!(session.warnings.is_empty(), "{:?}", session.warnings);
    assert!(stack.runner.specs()[0]
        .args
        .contains(&SKIP_PERMISSIONS_FLAG.to_string()));
}
