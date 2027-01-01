use super::*;

const RUN_ID: &str = "20261005-095643-b224";
const STAGE_NAME: &str = "fix";
const RUN_DIR: &str = "run-dir";
const VAULT_ROOT: &str = "vault";
const STRAY_FILE: &str = "test.txt";
const SCOPE_FAILURE_PREFIX: &str = "wrote outside its scope (restored): ";
const READ_ONLY_WARNING_PREFIX: &str = "read-only stage wrote outside its scope";

/// A non-autonomous session carries the run id, the stage name and the advisor switch-off.
#[test]
fn session_env_exports_run_and_stage() {
    let env = session_env(RUN_ID, STAGE_NAME, false);
    assert_eq!(env.get(ENV_RUN).map(String::as_str), Some(RUN_ID));
    assert_eq!(env.get(ENV_STAGE).map(String::as_str), Some(STAGE_NAME));
    assert_eq!(
        env.get(ENV_DISABLE_ADVISOR).map(String::as_str),
        Some(ENV_DISABLE_ADVISOR_ENABLED)
    );
    assert_eq!(env.get(AUTONOMOUS_ENV), None);
    assert_eq!(env.len(), 3);
}

/// An autonomous run exports the autonomous switch to its stage sessions.
#[test]
fn session_env_exports_autonomous_switch_for_autonomous_run() {
    let env = session_env(RUN_ID, STAGE_NAME, true);
    assert_eq!(
        env.get(AUTONOMOUS_ENV).map(String::as_str),
        Some(AUTONOMOUS_ENABLED)
    );
    assert_eq!(env.get(ENV_RUN).map(String::as_str), Some(RUN_ID));
    assert_eq!(env.len(), 4);
}

const DEFAULT_MODE: &str = "default";

/// Claude reporting another mode than the preferred one that was asked is a refusal.
#[test]
fn a_reported_mode_other_than_the_preferred_one_is_a_refusal() {
    assert!(permission_refused(
        PermissionMode::STAGE_PREFERRED,
        Some(DEFAULT_MODE)
    ));
}

/// Claude reporting the preferred mode back is no refusal.
#[test]
fn the_preferred_mode_being_honoured_is_not_a_refusal() {
    assert!(!permission_refused(
        PermissionMode::STAGE_PREFERRED,
        Some(PermissionMode::STAGE_PREFERRED.as_wire_str())
    ));
}

/// An init message without a permission mode leaves the session alone.
#[test]
fn a_silent_init_is_not_a_refusal() {
    assert!(!permission_refused(PermissionMode::STAGE_PREFERRED, None));
}

/// Only the preferred mode is replaced: the fallback is never asked twice.
#[test]
fn the_fallback_mode_is_never_replaced() {
    assert!(!permission_refused(
        PermissionMode::STAGE_FALLBACK,
        Some(DEFAULT_MODE)
    ));
}

/// The failure reason names both modes when claude ran another one than asked.
#[test]
fn the_note_names_both_modes_on_a_mismatch() {
    let note = permission_note(PermissionMode::STAGE_FALLBACK, Some(DEFAULT_MODE));
    assert!(note.contains("`default`"), "{note}");
    assert!(
        note.contains(&format!(
            "`{}`",
            PermissionMode::STAGE_FALLBACK.as_wire_str()
        )),
        "{note}"
    );
}

/// No note when claude honoured the mode or did not report one.
#[test]
fn the_note_is_empty_without_a_mismatch() {
    let asked = PermissionMode::STAGE_FALLBACK;
    assert_eq!(permission_note(asked, Some(asked.as_wire_str())), "");
    assert_eq!(permission_note(asked, None), "");
}

/// A mode reported under its legacy spelling is the mode asked, not a refusal.
#[test]
fn a_legacy_reported_spelling_is_not_a_refusal() {
    let asked = PermissionMode::STAGE_PREFERRED;
    assert!(!permission_refused(asked, Some(asked.legacy_wire_str())));
    assert_eq!(permission_note(asked, Some(asked.legacy_wire_str())), "");
}

#[test]
fn explicit_permission_modes_survive_a_previous_fallback() {
    let control = RunControl::default();
    control.fall_back_permission();
    for mode in PermissionMode::ALL {
        let requested = requested_permission_mode(Some(mode.as_wire_str())).unwrap();
        assert_eq!(requested, Some(mode));
        assert_eq!(control.permission_mode(requested), mode);
    }
    assert_eq!(
        control.permission_mode(None),
        PermissionMode::STAGE_FALLBACK
    );
}

#[test]
fn every_explicit_permission_mismatch_is_refused() {
    for asked in PermissionMode::ALL {
        for observed in PermissionMode::ALL {
            assert_eq!(
                explicit_permission_refused(asked, Some(observed.as_wire_str())),
                asked != observed
            );
        }
    }
}

/// A headless run names its stage mode even after a fallback: `dontAsk` unless asked otherwise.
#[test]
fn headless_runs_never_reach_the_permission_fallback() {
    let control = RunControl::default();
    control.fall_back_permission();
    for asked in [None, Some(DEFAULT_MODE)] {
        let requested = requested_stage_mode(asked, true).unwrap();
        assert_eq!(requested, Some(PermissionMode::DontAsk));
        assert_eq!(control.permission_mode(requested), PermissionMode::DontAsk);
    }
    let plan = PermissionMode::Plan;
    assert_eq!(
        requested_stage_mode(Some(plan.as_wire_str()), true).unwrap(),
        Some(plan)
    );
    assert_eq!(requested_stage_mode(None, false).unwrap(), None);
    assert_eq!(
        requested_stage_mode(Some(DEFAULT_MODE), false).unwrap(),
        Some(PermissionMode::Default)
    );
}

/// A headless stage may use the vault root beside its run directory; another stage may not.
#[test]
fn headless_stages_add_the_vault_root_beside_the_run_directory() {
    let run_dir = Path::new(RUN_DIR);
    let vault_root = Path::new(VAULT_ROOT);
    assert_eq!(
        stage_add_dirs(run_dir, Some(vault_root), true),
        vec![run_dir.to_path_buf(), vault_root.to_path_buf()]
    );
    assert_eq!(
        stage_add_dirs(run_dir, Some(vault_root), false),
        vec![run_dir.to_path_buf()]
    );
    assert_eq!(
        stage_add_dirs(run_dir, None, true),
        vec![run_dir.to_path_buf()]
    );
}

/// A job with its own workspace overrides the run workspace; without one the run's is kept.
#[test]
fn session_job_workspace_override_reaches_the_start_request() {
    let run = Path::new("ticket");
    let isolated = Path::new("run/iso/T1");
    assert_eq!(session_workspace(Some(isolated), run), isolated);
    assert_eq!(session_workspace(None, run), run);
}

const KNOWN_MODEL: &str = "claude-sonnet-4-5";
const UNKNOWN_MODEL: &str = "no-such-model";
const REPORTED_COST: f64 = 1.25;

fn counted_tokens() -> TokenUsage {
    TokenUsage {
        input_tokens: 1000,
        output_tokens: 500,
        ..TokenUsage::default()
    }
}

/// A reported cost wins over the grid for a known tier and leaves no pricing version.
#[test]
fn a_reported_cost_wins_over_the_grid_for_a_known_tier() {
    let usage = priced_usage(&counted_tokens(), Some(KNOWN_MODEL), Some(REPORTED_COST));
    assert_eq!(usage.cost_usd, Some(REPORTED_COST));
    assert_eq!(usage.pricing_version, None);
}

/// A known tier without a reported cost is priced by the grid and carries its version.
#[test]
fn a_known_tier_without_reported_cost_is_priced_by_the_grid() {
    let prices = PriceTable::from_env_or_embedded();
    let expected = prices.cost_usd(prices.tier_key(KNOWN_MODEL), &counted_tokens(), None);
    let usage = priced_usage(&counted_tokens(), Some(KNOWN_MODEL), None);
    assert_eq!(usage.cost_usd, Some(expected));
    assert_eq!(
        usage.pricing_version.as_deref(),
        Some(prices.pricing_version())
    );
}

/// An unknown tier without a reported cost has no cost at all.
#[test]
fn an_unknown_tier_without_reported_cost_has_no_cost() {
    let usage = priced_usage(&counted_tokens(), Some(UNKNOWN_MODEL), None);
    assert_eq!(usage.cost_usd, None);
    assert_eq!(usage.pricing_version, None);
}

fn stray_verdict(restored: bool) -> ScopeVerdict {
    ScopeVerdict {
        violations: vec![STRAY_FILE.to_string()],
        restored: if restored {
            vec![STRAY_FILE.to_string()]
        } else {
            Vec::new()
        },
    }
}

/// A completed read-only stage whose stray file was restored keeps its outcome with a warning.
#[test]
fn a_restored_stray_write_of_a_completed_read_only_stage_only_warns() {
    let consequence = scope_consequence(&stray_verdict(true), true, false);
    let ScopeConsequence::Warned(note) = consequence else {
        panic!("expected a warning, got {consequence:?}");
    };
    assert!(note.starts_with(READ_ONLY_WARNING_PREFIX), "{note}");
    assert!(note.ends_with(STRAY_FILE), "{note}");
}

/// A writer stage, a failed session or an unrestored path still fails the stage.
#[test]
fn writer_stages_failed_sessions_and_unrestored_paths_still_fail() {
    let failure = ScopeConsequence::Failed(format!("{SCOPE_FAILURE_PREFIX}{STRAY_FILE}"));
    assert_eq!(scope_consequence(&stray_verdict(true), true, true), failure);
    assert_eq!(
        scope_consequence(&stray_verdict(true), false, false),
        failure
    );
    assert_eq!(
        scope_consequence(&stray_verdict(false), true, false),
        failure
    );
}

/// A clean verdict leaves every stage alone.
#[test]
fn a_clean_verdict_has_no_consequence() {
    for (completed, writer) in [(true, true), (true, false), (false, false)] {
        assert_eq!(
            scope_consequence(&ScopeVerdict::default(), completed, writer),
            ScopeConsequence::Clean
        );
    }
}

/// Each stage session gets what the run has not spent yet; a spent cap starts no session.
#[test]
fn a_stage_session_is_capped_to_what_the_run_cap_leaves() {
    assert_eq!(remaining_budget(None, 4.0).unwrap(), None);
    assert_eq!(remaining_budget(Some(5.0), 1.5).unwrap(), Some(3.5));
    assert!(remaining_budget(Some(5.0), 5.0).is_err());
}

#[test]
fn the_resume_note_is_added_once() {
    let noted = with_resume_note("do the work");
    assert!(noted.starts_with("do the work"));
    assert!(noted.ends_with(RESUME_INSTRUCTION));
    assert_eq!(with_resume_note(&noted), noted);
}

struct BudgetRecorder {
    seen: Arc<std::sync::Mutex<Vec<Option<f64>>>>,
}

impl aidp_agents::AgentProvider for BudgetRecorder {
    fn id(&self) -> &str {
        "claude"
    }

    fn capabilities(&self) -> aidp_agents::Capabilities {
        aidp_agents::Capabilities::default()
    }

    fn start(
        &self,
        spec: aidp_agents::models::agent_spec::AgentSpec,
    ) -> Result<
        aidp_agents::models::agent_handle::AgentHandle,
        aidp_agents::models::enums::agent_error::AgentError,
    > {
        self.seen.lock().unwrap().push(spec.max_budget_usd);
        Err(aidp_agents::models::enums::agent_error::AgentError::UnsupportedControl)
    }
}

/// The session a stage launches carries what the cap of the run request leaves.
#[test]
fn a_dispatched_session_carries_the_rest_of_the_run_cap() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("native-budget");
    let home = workspace.path().to_str().unwrap().to_string();
    let _environment = aidp_testkit::env_guard::EnvGuard::with(&[
        ("HOME", Some(home.as_str())),
        ("USERPROFILE", Some(home.as_str())),
        ("AIDP_VAULT", Some("off")),
    ]);
    let state_dir = workspace.child("state");
    let project_dir = workspace.child("project");
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::create_dir_all(&project_dir).unwrap();
    let bus = Arc::new(aidp_gateway_base::bus::Bus::new());
    let projects = Arc::new(aidp_gateway_sessions::projects::Projects::load(&state_dir));
    let project = projects.add(project_dir.to_str().unwrap());
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sessions = aidp_gateway_sessions::sessions::SessionManager::load_with_runner(
        &state_dir,
        bus.clone(),
        projects.clone(),
        Arc::new(aidp_core::process_runner::ScriptedProcessRunner::new()),
    )
    .with_provider("claude", Arc::new(BudgetRecorder { seen: seen.clone() }));
    let deps = Arc::new(NativeDeps::new(
        sessions,
        projects,
        bus,
        Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
        Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
        &state_dir,
        None,
    ));
    let state = aidp_core::models::run_state::RunState {
        run_id: RUN_ID.to_string(),
        run_dir: workspace.child(RUN_DIR),
        workspace_root: project_dir.clone(),
        ..Default::default()
    };
    let request = aidp_gateway_base::models::native_run_start::StartNativeRun {
        project_id: project.id,
        no_vault: true,
        max_budget_usd: Some(5.0),
        ..Default::default()
    };
    let database = aidp_core::run::database_for(None, &project_dir).unwrap();
    let store = RunStore::create_in(database, state, &request, project_dir.clone()).unwrap();
    let dispatcher = Dispatcher::new(
        deps,
        Arc::new(store),
        Arc::new(serde_yaml::from_str("version: 7\nid: demo\nstages: []\n").unwrap()),
        Arc::default(),
    );
    let job = SessionJob {
        stage: aidp_core::models::stage_spec::StageSpec {
            name: STAGE_NAME.to_string(),
            agent: aidp_core::models::enums::AgentRole::Executor,
            agent_type: "executor".to_string(),
            model: aidp_core::models::enums::ModelTier::Medium,
            effort: None,
            skills: Vec::new(),
            needs: Vec::new(),
            outputs: Vec::new(),
            scope: None,
            isolation: None,
            gate: None,
            when: None,
            retries: 0,
            soft_pause: false,
            loop_linked: false,
            reply_schema: aidp_core::models::enums::reply_schema_kind::ReplySchemaKind::Standard,
            contracts: Vec::new(),
        },
        label: STAGE_NAME.to_string(),
        prompt: "do the work".to_string(),
        reply_dir: workspace.child(RUN_DIR),
        declared_outputs: Vec::new(),
        guard_scope: false,
        workspace: None,
    };

    let launched = dispatcher.launch(&job, &job.prompt, PermissionMode::Default, None, Some(1.5));

    assert_eq!(*seen.lock().unwrap(), [Some(3.5)], "{launched:?}");
}
