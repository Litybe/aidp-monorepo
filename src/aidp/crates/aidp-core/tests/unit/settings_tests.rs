//! Tests for the settings sections and their accessors.

use super::*;
use crate::models::agents_settings::AgentsSettings;
use std::time::Duration;

const ONE_FIELD_PER_SECTION: &str = "programs:
  git: /opt/git
network:
  read_timeout_seconds: 7
gateway:
  action_timeout_seconds: 11
agents:
  distill_model: opus
doctor_tuning:
  tick_seconds: 5
memory:
  hook_k: 3
  source_weights:
    ticket: 0.2
caches:
  swr_max_entries: 9
";

/// Settings parsed from `text`, one section at a time as `Config` embeds them.
fn parse(text: &str) -> SystemSettings {
    serde_yaml::from_str(text).unwrap()
}

/// An empty document yields every documented default.
#[test]
fn empty_yaml_yields_every_default() {
    let settings = parse("{}");
    assert_eq!(settings, SystemSettings::default());
    assert_eq!(settings.programs.git(), "git");
    assert_eq!(settings.programs.powershell(), "powershell");
    assert_eq!(settings.network.connect_timeout(), Duration::from_secs(10));
    assert_eq!(
        settings.network.long_read_timeout(),
        Duration::from_secs(900)
    );
    assert_eq!(settings.gateway.max_live_sessions(), 32);
    assert_eq!(settings.gateway.action_timeout(), Duration::from_secs(300));
    assert_eq!(
        settings.gateway.unity_refresh_timeout(),
        Duration::from_secs(660)
    );
    assert_eq!(settings.agents.pr_fix_model(), "sonnet");
    assert_eq!(
        settings.agents.embedding_model(),
        "potion-multilingual-128M"
    );
    assert_eq!(settings.doctor_tuning.retry_backoff_base_ms(), 120_000);
    assert_eq!(settings.doctor_tuning.min_confidence(), 0.7);
    assert_eq!(settings.memory.markdown_max_chars(), 1200);
    assert_eq!(settings.memory.vector_cache_max_bytes(), 268_435_456);
    assert_eq!(settings.memory.source_weights.memory, 1.5);
    assert_eq!(settings.memory.source_weights.ticket, 0.7);
    assert_eq!(settings.caches.pr_rules_ttl_ms(), 3_600_000);
    assert_eq!(settings.caches.worktrees_ttl(), Duration::from_secs(20));
}

/// One key per section overrides it and leaves its siblings at their defaults.
#[test]
fn one_key_per_section_overrides_only_that_key() {
    let settings = parse(ONE_FIELD_PER_SECTION);
    let defaults = SystemSettings::default();
    assert_eq!(settings.programs.git(), "/opt/git");
    assert_eq!(settings.programs.gh(), "gh");
    assert_eq!(settings.network.read_timeout(), Duration::from_secs(7));
    assert_eq!(settings.network.write_timeout(), Duration::from_secs(30));
    assert_eq!(settings.gateway.action_timeout(), Duration::from_secs(11));
    assert_eq!(settings.gateway.max_open_streams(), 64);
    assert_eq!(settings.agents.distill_model(), "opus");
    assert_eq!(settings.agents.distill_timeout(), Duration::from_secs(180));
    assert_eq!(
        settings.doctor_tuning.tick_interval(),
        Duration::from_secs(5)
    );
    assert_eq!(settings.doctor_tuning.max_investigation_failures(), 2);
    assert_eq!(settings.memory.hook_k(), 3);
    assert_eq!(settings.memory.source_weights.ticket, 0.2);
    assert_eq!(settings.memory.source_weights.doc, 1.0);
    assert_eq!(settings.memory.hook_max_chars(), 9000);
    assert_eq!(settings.caches.swr_max_entries(), 9);
    assert_eq!(settings.caches.catalog_ttl(), Duration::from_secs(30));
    assert_eq!(
        settings.gateway.git_push_timeout(),
        defaults.gateway.git_push_timeout()
    );
}

/// A zero ceiling or timeout reads as 1.
#[test]
fn zero_clamps_to_one() {
    let settings = parse(
        "network:\n  connect_timeout_seconds: 0\ngateway:\n  max_live_sessions: 0\n  git_push_timeout_seconds: 0\ncaches:\n  swr_max_entries: 0\n  pr_status_ttl_ms: 0\nmemory:\n  busy_timeout_ms: 0\n",
    );
    assert_eq!(settings.network.connect_timeout(), Duration::from_secs(1));
    assert_eq!(settings.gateway.max_live_sessions(), 1);
    assert_eq!(settings.gateway.git_push_timeout(), Duration::from_secs(1));
    assert_eq!(settings.caches.swr_max_entries(), 1);
    assert_eq!(settings.caches.pr_status_ttl_ms(), 1);
    assert_eq!(settings.memory.busy_timeout(), Duration::from_millis(1));
}

/// A blank program name falls back to the default executable; others are trimmed.
#[test]
fn blank_program_falls_back_to_default() {
    let settings = parse("programs:\n  git: \"   \"\n  gh: \" gh.exe \"\n");
    assert_eq!(settings.programs.git(), "git");
    assert_eq!(settings.programs.gh(), "gh.exe");
}

/// Ratios are clamped to 0..=1 and the overlap stays below the chunk size.
#[test]
fn ratios_are_clamped_and_overlap_stays_below_chunk() {
    let settings = parse(
        "doctor_tuning:\n  min_confidence: 3.0\nmemory:\n  mmr_lambda: -2.0\n  dedup_similarity: 1.5\n  markdown_max_chars: 100\n  markdown_overlap_chars: 500\n",
    );
    assert_eq!(settings.doctor_tuning.min_confidence(), 1.0);
    assert_eq!(settings.memory.mmr_lambda(), 0.0);
    assert_eq!(settings.memory.dedup_similarity(), 1.0);
    assert_eq!(settings.memory.markdown_overlap_chars(), 99);
}

/// Installing settings changes what `current` returns; nextest isolates the process.
#[test]
fn install_replaces_current_and_ignores_an_equal_value() {
    assert_eq!(*current(), SystemSettings::default());
    let mut changed = SystemSettings::default();
    changed.memory.hook_k = 5;
    install(changed.clone());
    let first = current();
    assert_eq!(first.memory.hook_k(), 5);
    install(changed);
    assert!(Arc::ptr_eq(&first, &current()));
}

/// Hand-edited model names that could be read as options or paths fall back to the defaults.
#[test]
fn unsafe_agent_names_fall_back_to_the_defaults() {
    let mut agents = AgentsSettings::default();
    for bad in ["../x", "a/b", "a\\b", "C:x", ".", "..", "-m"] {
        agents.embedding_model = bad.to_string();
        assert_eq!(
            agents.embedding_model(),
            "potion-multilingual-128M",
            "{bad}"
        );
    }
    agents.embedding_model = " custom ".to_string();
    assert_eq!(agents.embedding_model(), "custom");
    for bad in ["--evil", "two words", "a\tb"] {
        agents.pr_fix_model = bad.to_string();
        agents.distill_model = bad.to_string();
        assert_eq!(agents.pr_fix_model(), "sonnet", "{bad}");
        assert_eq!(
            agents.distill_model(),
            AgentsSettings::default().distill_model,
            "{bad}"
        );
    }
    agents.pr_fix_model = "opus".to_string();
    assert_eq!(agents.pr_fix_model(), "opus");
}

/// Settings with `field` of `section` set to `value`, as a file would carry them.
fn with(section: &str, field: &str, value: &str) -> SystemSettings {
    parse(&format!("{section}:\n  {field}: {value}\n"))
}

/// Each family of numeric accessors clamps to its exact upper bound; without the clamp these return the stored value.
#[test]
fn accessors_clamp_to_their_upper_bound() {
    let huge = u64::MAX.to_string();
    let seconds = with("gateway", "action_timeout_seconds", &huge);
    assert_eq!(
        seconds.gateway.action_timeout(),
        Duration::from_secs(604_800)
    );
    let hook = with("agents", "hook_deadline_seconds", "86400");
    assert_eq!(hook.agents.hook_deadline(), Duration::from_secs(30));
    let millis = with("caches", "pr_status_ttl_ms", "9000000000000");
    assert_eq!(millis.caches.pr_status_ttl_ms(), 604_800_000);
    let minutes = with("memory", "vector_cache_idle_minutes", &huge);
    assert_eq!(
        minutes.memory.vector_cache_idle(),
        Duration::from_secs(10_080 * 60)
    );
    let agent_job = with("gateway", "agent_job_timeout_minutes", "4000000000");
    assert_eq!(agent_job.gateway.agent_job_timeout_minutes(), 10_080);
    let days = with("memory", "stale_after_days", "9000000000");
    assert_eq!(days.memory.stale_after_days(), 36_500);
    let count = with("gateway", "max_live_sessions", "99999999");
    assert_eq!(count.gateway.max_live_sessions(), 10_000);
    let size = with("memory", "max_file_bytes", &huge);
    assert_eq!(size.memory.max_file_bytes(), 1_099_511_627_776);
    let retries = with("doctor_tuning", "max_transient_retries", "50000");
    assert_eq!(retries.doctor_tuning.max_transient_retries(), 10_000);
    let none = with("doctor_tuning", "max_transient_retries_per_ticket", "0");
    assert_eq!(none.doctor_tuning.max_transient_retries_per_ticket(), 0);
}

/// A stored `u64::MAX` timeout can be added to an `Instant`; unclamped it panics on overflow.
#[test]
fn a_huge_stored_timeout_does_not_overflow_an_instant() {
    let settings = with("gateway", "action_timeout_seconds", &u64::MAX.to_string());
    install(settings);
    let deadline = std::time::Instant::now() + current().gateway.action_timeout();
    assert!(deadline > std::time::Instant::now());
}

/// Source weights are bounded to 0..=1000 through `clamped`.
#[test]
fn source_weights_are_clamped() {
    let settings = parse("memory:\n  source_weights:\n    code: 5000\n    doc: -3\n");
    let weights = settings.memory.source_weights();
    assert_eq!(weights.code, 1000.0);
    assert_eq!(weights.doc, 0.0);
    assert_eq!(weights.memory, 1.5);
}
