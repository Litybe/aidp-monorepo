//! Tests for the Jira defaults of the dispatcher configuration.

use super::*;
use std::fs;

/// Dispatcher config selecting the flow launch mode.
const FLOW_LAUNCH_CONFIG: &str = "dispatcher:\n  launch: flow\n";

/// A config without `launch` launches sessions.
#[test]
fn config_without_launch_defaults_to_session() {
    let cfg: Config = serde_yaml::from_str("dispatcher:\n  slots: 2\n").unwrap();
    assert_eq!(cfg.dispatcher.launch, DispatcherLaunch::Session);
    assert_eq!(
        DispatcherConfig::default().launch,
        DispatcherLaunch::Session
    );
}

/// `launch: flow` selects the flow launch mode.
#[test]
fn config_launch_flow_parses_to_flow() {
    let cfg: Config = serde_yaml::from_str(FLOW_LAUNCH_CONFIG).unwrap();
    assert_eq!(cfg.dispatcher.launch, DispatcherLaunch::Flow);
}

/// `per_ticket` takes numbers and suffixed amounts and keeps the defaults of the other routes.
#[test]
fn per_ticket_budget_parses_suffixed_amounts() {
    let cfg: Config =
        serde_yaml::from_str("budget:\n  per_ticket:\n    code: 4M\n    doc: 250000\n").unwrap();
    let per_ticket = &cfg.budget.per_ticket;
    assert_eq!(per_ticket.limit_for(Some(BudgetRoute::Code)), 4_000_000);
    assert_eq!(per_ticket.limit_for(Some(BudgetRoute::Doc)), 250_000);
    assert_eq!(per_ticket.limit_for(Some(BudgetRoute::Art)), 1_500_000);
    assert_eq!(per_ticket.limit_for(None), 2_000_000);
}

/// Night mode is off by default and `stop_at_7d_percent` is unset.
#[test]
fn night_mode_defaults_to_off() {
    let cfg = Config::default();
    assert!(!cfg.dispatcher.night.enabled);
    assert_eq!(cfg.dispatcher.stop_at_7d_percent, None);
}

/// The model policy reads route, stage and tier.
#[test]
fn models_policy_parses() {
    let cfg: Config = serde_yaml::from_str("models:\n  art:\n    review: sonnet\n").unwrap();
    assert_eq!(
        cfg.models["art"]["review"],
        aidp_core::models::enums::ModelTier::Medium
    );
}

/// Pixellab defaults: no reserve, ten generations per ticket.
#[test]
fn pixellab_budget_defaults() {
    let pixellab = Config::default().budget.pixellab;
    assert_eq!(pixellab.min_reserve, 0.0);
    assert_eq!(pixellab.per_ticket, 10);
}

fn config_dir_of(vault: &std::path::Path) -> std::path::PathBuf {
    crate::store::TicketStore::open(vault)
        .unwrap()
        .config_dir()
        .unwrap()
        .to_path_buf()
}

#[test]
fn defaults_when_the_config_file_is_absent() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("config-absent");
    let dir = config_dir_of(workspace.path());
    std::fs::remove_file(dir.join(CONFIG_YAML_FILE)).unwrap();

    assert_eq!(load(workspace.path()), Config::default());
}

#[test]
fn invalid_yaml_falls_back_to_defaults_without_panicking() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("config-invalid");
    let dir = config_dir_of(workspace.path());
    std::fs::write(dir.join(CONFIG_YAML_FILE), "not: [valid: yaml").unwrap();

    assert_eq!(load(workspace.path()), Config::default());
}

#[test]
fn default_yaml_parses_into_the_default_config() {
    let parsed: Config = serde_yaml::from_str(default_yaml()).expect("default_yaml() parses");

    assert_eq!(parsed, Config::default());
}

fn routing_of(yaml: &str) -> Routing {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("routing");
    let dir = config_dir_of(workspace.path());
    std::fs::write(dir.join(ROUTING_FILE), yaml).unwrap();
    load_routing(workspace.path())
}

#[test]
fn routing_resolves_template_for_a_known_repo() {
    let routing = routing_of(
        "repos:\n  cheat-alerts-service: { template: dev-csharp }\n  aidp-viewer: { template: dev-aidp-viewer }\n",
    );

    assert_eq!(
        routing.template_for("cheat-alerts-service"),
        Some("dev-csharp")
    );
    assert_eq!(routing.template_for("aidp-viewer"), Some("dev-aidp-viewer"));
    assert_eq!(routing.template_for("unknown-service"), None);
}

#[test]
fn routing_keeps_repos_when_a_rule_is_malformed() {
    let routing = routing_of(
        "repos:\n  cheat-alerts-service: { template: dev-csharp }\nrules:\n  - match: \"PIXEL-*\"\n    service: cheat-alerts-service\n",
    );

    assert_eq!(
        routing.template_for("cheat-alerts-service"),
        Some("dev-csharp")
    );
    assert!(routing.rules.is_empty());
}

#[test]
fn routing_loads_a_well_formed_full_file() {
    let routing = routing_of(
        "defaults:\n  track: standard\n\
         rules:\n  \
         - match: { component: cheat-alerts-service }\n    service: cheat-alerts-service\n  \
         - match: { label: aidp-viewer }\n    service: aidp-viewer\n\
         repos:\n  \
         cheat-alerts-service: { template: dev-csharp }\n  \
         aidp-viewer: { template: dev-aidp-viewer }\n",
    );

    assert_eq!(
        routing.defaults.track,
        Some(crate::models::track::Track::Standard)
    );
    assert_eq!(routing.rules.len(), 2);
    assert_eq!(routing.rules[0].service, "cheat-alerts-service");
    assert_eq!(routing.rules[1].service, "aidp-viewer");
    assert_eq!(
        routing.template_for("cheat-alerts-service"),
        Some("dev-csharp")
    );
}

/// A BOM (UTF-8) or a UTF-16 file reads as the YAML it holds, never as defaults.
#[test]
fn a_config_file_with_a_bom_or_in_utf16_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(CONFIG_YAML_FILE);
    let text = "dispatcher:\n  paused: true\n  slots: 7\n";
    let mut utf8 = vec![0xEF, 0xBB, 0xBF];
    utf8.extend_from_slice(text.as_bytes());
    let mut utf16 = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    for bytes in [utf8, utf16] {
        fs::write(&file, &bytes).unwrap();
        let config = load_dir(dir.path());
        assert!(config.dispatcher.paused);
        assert_eq!(config.dispatcher.slots, 7);
        assert_eq!(config_error_dir(dir.path()), None);
    }
}

#[test]
fn default_state_labels_follow_the_configured_prefix() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(CONFIG_YAML_FILE),
        "github:\n  label_prefix: \"bot:\"\n",
    )
    .unwrap();

    let github = load_dir(dir.path()).github;

    assert_eq!(github.status_labels["todo"], "bot:ready");
    assert!(github.phase_labels.contains(&"bot:review".to_string()));
}

/// An unparseable `config.yaml` or `routing.yaml` is reported with its file name; blank or absent is fine.
#[test]
fn an_unparseable_file_is_reported_and_a_missing_one_is_not() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(config_error_dir(dir.path()), None);
    fs::write(dir.path().join(CONFIG_YAML_FILE), "  \n").unwrap();
    assert_eq!(config_error_dir(dir.path()), None);
    fs::write(dir.path().join(CONFIG_YAML_FILE), "dispatcher: [oops\n").unwrap();
    assert!(config_error_dir(dir.path())
        .unwrap()
        .contains(CONFIG_YAML_FILE));
    fs::write(
        dir.path().join(CONFIG_YAML_FILE),
        "dispatcher:\n  slots: many\n",
    )
    .unwrap();
    assert!(config_error_dir(dir.path())
        .unwrap()
        .contains(CONFIG_YAML_FILE));
    fs::write(dir.path().join(CONFIG_YAML_FILE), "").unwrap();
    fs::write(dir.path().join(ROUTING_FILE), "repos: {a\n").unwrap();
    assert!(config_error_dir(dir.path()).unwrap().contains(ROUTING_FILE));
}

/// A file whose modified time and length did not change is not read again: its last verdict stands.
#[test]
fn an_unchanged_file_is_not_read_again_to_check_its_validity() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(CONFIG_YAML_FILE);
    let valid = "dispatcher:
  paused: true
";
    fs::write(&file, valid).unwrap();
    let stamp = fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(config_error_dir(dir.path()), None);

    let invalid = format!(
        "{:<width$}
",
        "dispatcher: [oops",
        width = valid.len() - 1
    );
    fs::write(&file, &invalid).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    assert_eq!(fs::metadata(&file).unwrap().len(), valid.len() as u64);
    assert_eq!(config_error_dir(dir.path()), None);

    fs::write(
        &file,
        format!(
            "{invalid}
"
        ),
    )
    .unwrap();
    assert!(config_error_dir(dir.path())
        .unwrap()
        .contains(CONFIG_YAML_FILE));
}

/// A `gateway:` section overrides every field.
#[test]
fn gateway_section_overrides_each_field() {
    let yaml = "gateway:\n  max_live_sessions: 5\n  read_only_sessions: 2\n  max_open_streams: 7\n  agent_job_timeout_minutes: 12\n";
    let gateway = serde_yaml::from_str::<Config>(yaml).unwrap().gateway;
    assert_eq!(gateway.max_live_sessions(), 5);
    assert_eq!(gateway.read_only_sessions(), 2);
    assert_eq!(gateway.max_open_streams(), 7);
    assert_eq!(gateway.agent_job_timeout_minutes(), 12);
}

/// An empty file yields today's gateway values.
#[test]
fn gateway_defaults_match_the_historical_constants() {
    let gateway = serde_yaml::from_str::<Config>("{}").unwrap().gateway;
    assert_eq!(gateway.max_live_sessions(), 32);
    assert_eq!(gateway.read_only_sessions(), 3);
    assert_eq!(gateway.max_open_streams(), 64);
    assert_eq!(gateway.agent_job_timeout_minutes(), 90);
}

/// A zero ceiling is clamped to 1.
#[test]
fn gateway_zero_is_clamped_to_one() {
    let yaml = "gateway:\n  max_live_sessions: 0\n  read_only_sessions: 0\n  max_open_streams: 0\n  agent_job_timeout_minutes: 0\n";
    let gateway = serde_yaml::from_str::<Config>(yaml).unwrap().gateway;
    assert_eq!(gateway.max_live_sessions(), 1);
    assert_eq!(gateway.read_only_sessions(), 1);
    assert_eq!(gateway.max_open_streams(), 1);
    assert_eq!(gateway.agent_job_timeout_minutes(), 1);
}

/// Applying a vault's config installs its settings and a rewrite updates them.
#[test]
fn apply_installs_settings_and_a_rewrite_updates_them() {
    let vault = tempfile::tempdir().unwrap();
    let isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let file = isolated.state_dir().join(CONFIG_YAML_FILE);
    fs::write(
        &file,
        "memory:\n  hook_k: 4\ngateway:\n  action_timeout_seconds: 42\n",
    )
    .unwrap();
    assert!(apply_system_settings(vault.path()));
    let installed = aidp_core::settings::current();
    assert_eq!(installed.memory.hook_k(), 4);
    assert_eq!(
        installed.gateway.action_timeout(),
        std::time::Duration::from_secs(42)
    );
    assert_eq!(installed.programs.git(), "git");

    fs::write(&file, "memory:\n  hook_k: 8\n  max_file_bytes: 12345678\n").unwrap();
    assert!(apply_system_settings(vault.path()));
    let reloaded = aidp_core::settings::current();
    assert_eq!(reloaded.memory.hook_k(), 8);
    assert_eq!(reloaded.memory.max_file_bytes(), 12_345_678);
    assert_eq!(reloaded.gateway.action_timeout().as_secs(), 300);
}

/// An invalid or mistyped file keeps the installed settings; without the guard it would install defaults.
#[test]
fn an_invalid_config_keeps_the_installed_settings() {
    let vault = tempfile::tempdir().unwrap();
    let isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let file = isolated.state_dir().join(CONFIG_YAML_FILE);
    fs::write(&file, "gateway:\n  max_live_sessions: 7\n").unwrap();
    assert!(apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );

    fs::write(&file, "gateway: [unclosed\n  : :\n").unwrap();
    assert!(!apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );

    fs::write(&file, "dispatcher:\n  slots: many\n").unwrap();
    assert!(!apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );
}

/// A missing file installs the defaults.
#[test]
fn a_missing_config_installs_the_defaults() {
    let vault = tempfile::tempdir().unwrap();
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let mut changed = aidp_core::models::system_settings::SystemSettings::default();
    changed.gateway.max_live_sessions = 9;
    aidp_core::settings::install(changed);
    assert!(apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        32
    );
}

/// Plain `load` of another vault never touches the installed settings.
#[test]
fn load_does_not_install() {
    let first = tempfile::tempdir().unwrap();
    let isolated = aidp_state::vault_binding::IsolatedState::bind(first.path()).unwrap();
    fs::write(
        isolated.state_dir().join(CONFIG_YAML_FILE),
        "gateway:\n  max_live_sessions: 7\n",
    )
    .unwrap();
    assert!(apply_system_settings(first.path()));
    drop(isolated);

    let second = tempfile::tempdir().unwrap();
    let other = aidp_state::vault_binding::IsolatedState::bind(second.path()).unwrap();
    fs::write(
        other.state_dir().join(CONFIG_YAML_FILE),
        "gateway:\n  max_live_sessions: 3\n",
    )
    .unwrap();
    assert_eq!(load(second.path()).gateway.max_live_sessions, 3);
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );
}

/// Every new section parses from a top-level key of `config.yaml` and leaves the rest at default.
#[test]
fn new_sections_parse_from_top_level_keys() {
    let config: Config = serde_yaml::from_str(
        "programs:\n  gh: gh2\nnetwork:\n  connect_timeout_seconds: 3\nagents:\n  hook_deadline_seconds: 4\ndoctor_tuning:\n  max_transient_retries: 9\nmemory:\n  code_max_chars: 77\ncaches:\n  squad_ttl_ms: 5\n",
    )
    .unwrap();
    let system = config.system();
    assert_eq!(system.programs.gh(), "gh2");
    assert_eq!(system.network.connect_timeout_seconds, 3);
    assert_eq!(system.agents.hook_deadline_seconds, 4);
    assert_eq!(system.doctor_tuning.max_transient_retries, 9);
    assert_eq!(system.memory.code_max_chars, 77);
    assert_eq!(system.caches.squad_ttl_ms, 5);
    assert_eq!(system.programs.git(), "git");
    assert_eq!(config.dispatcher, DispatcherConfig::default());
}

/// Applying a state directory without a database or a config creates nothing; the old path opened the database and wrote a default file.
#[test]
fn apply_creates_nothing_for_a_missing_config() {
    let root = tempfile::tempdir().unwrap();
    let absent = root.path().join("absent");
    assert!(apply_dir(&absent));
    assert!(!absent.exists());
    let empty = root.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(apply_dir(&empty));
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
}

/// A broken routing.yaml beside a valid config.yaml no longer blocks it; the old path refused both.
#[test]
fn an_invalid_routing_file_does_not_block_the_config() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(ROUTING_FILE), "rules: [unclosed").unwrap();
    fs::write(
        dir.path().join(CONFIG_YAML_FILE),
        "gateway:\n  max_live_sessions: 5\n",
    )
    .unwrap();
    assert!(apply_dir(dir.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        5
    );
}

/// An unparsable config keeps the settings in force and reports false.
#[test]
fn an_unparsable_config_installs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(CONFIG_YAML_FILE), "gateway: [unclosed").unwrap();
    assert!(!apply_dir(dir.path()));
    assert_eq!(
        aidp_core::settings::current(),
        std::sync::Arc::new(aidp_core::models::system_settings::SystemSettings::default())
    );
}

/// Programs are installed on every apply like any other section; the old once-per-process lock kept git at X.
#[test]
fn programs_are_applied_on_every_call() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(CONFIG_YAML_FILE);
    fs::write(&file, "programs:\n  git: /opt/x/git\n").unwrap();
    assert!(apply_dir(dir.path()));
    assert_eq!(aidp_core::settings::current().programs.git(), "/opt/x/git");

    fs::write(
        &file,
        "programs:\n  git: /opt/y/git\ngateway:\n  max_live_sessions: 6\n",
    )
    .unwrap();
    assert!(apply_dir(dir.path()));
    let current = aidp_core::settings::current();
    assert_eq!(current.gateway.max_live_sessions(), 6);
    assert_eq!(current.programs.git(), "/opt/y/git");
}

/// A file that vanishes or is truncated after it was applied keeps the installed settings; the old code installed the defaults.
#[test]
fn a_vanished_or_emptied_config_keeps_the_applied_settings() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(CONFIG_YAML_FILE);
    fs::write(&file, "gateway:\n  max_live_sessions: 7\n").unwrap();
    assert!(apply_dir(dir.path()));
    fs::remove_file(&file).unwrap();
    assert!(!apply_dir(dir.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );
    fs::write(&file, "").unwrap();
    assert!(!apply_dir(dir.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        7
    );
    fs::write(&file, "gateway:\n  max_live_sessions: 8\n").unwrap();
    assert!(apply_dir(dir.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        8
    );
}

/// A typo in a system section is reported and the rest of the file is applied; the file stays valid.
#[test]
fn an_unknown_key_is_reported_and_the_rest_applied() {
    let text = "gateway:\n  max_live_sesions: 5\n  max_open_streams: 9\nmemory:\n  source_weights:\n    docs: 2\ndispatcher:\n  slots: 2\nflavour: 1\n";
    assert_eq!(
        unknown_in_text(text),
        vec!["gateway.max_live_sesions", "memory.source_weights.docs"]
    );
    let vault = tempfile::tempdir().unwrap();
    let isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    fs::write(isolated.state_dir().join(CONFIG_YAML_FILE), text).unwrap();
    assert!(apply_system_settings(vault.path()));
    assert_eq!(aidp_core::settings::current().gateway.max_open_streams(), 9);
    assert_eq!(
        unknown_system_settings(vault.path()),
        vec!["gateway.max_live_sesions", "memory.source_weights.docs"]
    );
}

/// An edit that keeps the length and the modification time is still applied; the stamp alone missed it.
#[test]
fn an_equal_length_edit_with_the_same_mtime_is_applied() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(CONFIG_YAML_FILE);
    fs::write(&file, "memory:\n  hook_k: 4\n").unwrap();
    let modified = fs::metadata(&file).unwrap().modified().unwrap();
    assert!(apply_dir(dir.path()));
    assert_eq!(aidp_core::settings::current().memory.hook_k(), 4);
    fs::write(&file, "memory:\n  hook_k: 5\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert!(apply_dir(dir.path()));
    assert_eq!(aidp_core::settings::current().memory.hook_k(), 5);
}

/// A default-directory answer is not remembered: once a database is bound elsewhere its directory wins; the old cache stayed on the default.
#[test]
fn a_default_fallback_is_not_cached_once_a_database_is_bound() {
    use aidp_util::env::ALLOW_DEFAULT_STATE_ENV;
    use aidp_util::env::{GATEWAY_DIR_ACK_ENV, GATEWAY_DIR_ENV};
    let default_dir = tempfile::tempdir().unwrap();
    fs::write(
        default_dir.path().join(CONFIG_YAML_FILE),
        "gateway:\n  max_live_sessions: 11\n",
    )
    .unwrap();
    std::env::set_var(ALLOW_DEFAULT_STATE_ENV, "1");
    std::env::set_var(GATEWAY_DIR_ENV, default_dir.path());
    std::env::set_var(GATEWAY_DIR_ACK_ENV, default_dir.path());
    let vault = tempfile::tempdir().unwrap();
    assert!(apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        11
    );
    let isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    fs::write(
        isolated.state_dir().join(CONFIG_YAML_FILE),
        "gateway:\n  max_live_sessions: 12\n",
    )
    .unwrap();
    assert!(apply_system_settings(vault.path()));
    assert_eq!(
        aidp_core::settings::current().gateway.max_live_sessions(),
        12
    );
}

#[test]
fn an_unreadable_configuration_says_why_as_a_variant() {
    let error = config_of_text(Path::new("config.yaml"), "dispatcher: [").unwrap_err();
    assert!(matches!(error, ConfigError::Invalid { .. }));
    assert!(error.to_string().starts_with("invalid config.yaml: "));
}
