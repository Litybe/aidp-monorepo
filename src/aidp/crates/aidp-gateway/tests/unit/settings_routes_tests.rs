use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::fs;

const CONFIG: &str = include_str!("../fixtures/settings/config.yaml");
const ROUTING: &str = include_str!("../fixtures/settings/routing.yaml");

fn vault_with(config: Option<&str>, routing: Option<&str>) -> TempWorkspace {
    let vault = TempWorkspace::new("settings-vault");
    if let Some(text) = config {
        aidp_tickets::testing::write_config(vault.path(), text);
    }
    if let Some(text) = routing {
        aidp_tickets::testing::write_routing(vault.path(), text);
    }
    vault
}

fn text_of(vault: &TempWorkspace, name: &str) -> String {
    fs::read_to_string(todo_file(vault.path(), name).unwrap()).unwrap()
}

fn paths_of(outcome: Outcome) -> Vec<String> {
    match outcome {
        Err(SettingsFailure::Issues(issues)) => {
            issues.into_iter().map(|found| found.path).collect()
        }
        other => panic!("expected issues, got {other:?}"),
    }
}

fn assert_reported(paths: &[String], expected: &[&str]) {
    for path in expected {
        assert!(
            paths.iter().any(|found| found == path),
            "missing {path} in {paths:?}"
        );
    }
}

#[test]
fn reading_the_budget_of_a_missing_file_gives_the_defaults() {
    let vault = vault_with(None, None);

    let body = read(Some(vault.path()), SettingsSection::Budget).unwrap();

    assert_eq!(body["budget"]["per_ticket"]["code"], 3_000_000);
    assert_eq!(body["budget"]["pixellab"]["per_ticket"], 10);
    assert_eq!(body["dispatcher"]["slots"], 3);
    assert_eq!(body["dispatcher"]["test_slots"], 1);
    assert_eq!(body["dispatcher"]["bug_slots"], 1);
    assert_eq!(body["dispatcher"]["night"]["start"], "22:00");
    assert_eq!(body["dispatcher"]["stop_at_7d_percent"], Value::Null);
}

#[test]
fn a_budget_put_changes_only_the_given_keys_and_keeps_the_comments() {
    let vault = vault_with(Some(CONFIG), None);
    let body = json!({
        "budget": { "per_ticket": { "code": "4M", "art": 900000 }, "pixellab": { "min_reserve": 2.5 } },
        "dispatcher": { "slots": 2, "test_slots": 2, "bug_slots": 2, "stop_at_7d_percent": 85, "night": { "enabled": true } },
    });

    let (reply, changed) = write(Some(vault.path()), SettingsSection::Budget, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["reloadRequired"], false);
    assert_eq!(reply["budget"]["per_ticket"]["code"], 4_000_000);
    assert_eq!(reply["budget"]["per_ticket"]["art"], 900_000);
    assert_eq!(reply["dispatcher"]["slots"], 2);
    assert_eq!(reply["dispatcher"]["test_slots"], 2);
    assert_eq!(reply["dispatcher"]["bug_slots"], 2);
    assert_eq!(reply["dispatcher"]["stop_at_7d_percent"], 85.0);
    assert_eq!(reply["dispatcher"]["night"]["enabled"], true);
    assert_eq!(reply["dispatcher"]["night"]["end"], "07:00");
    let text = text_of(&vault, CONFIG_FILE);
    assert!(text.contains("# aidp ticket dispatcher configuration"));
    assert!(text.contains("# tickets in-progress at once"));
    assert!(text.contains("dispatcher_extra_note: kept"));
    assert!(text.contains("    code: 4M"));
    let config = todo_file(vault.path(), CONFIG_FILE).unwrap();
    assert!(fs::read_dir(config.parent().unwrap())
        .unwrap()
        .all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")));
}

#[test]
fn a_null_stop_threshold_removes_the_key() {
    let vault = vault_with(
        Some("dispatcher:\n  slots: 2\n  stop_at_7d_percent: 90\n"),
        None,
    );

    let (reply, changed) = write(
        Some(vault.path()),
        SettingsSection::Budget,
        &json!({ "dispatcher": { "stop_at_7d_percent": null } }),
    )
    .unwrap();

    assert!(changed);
    assert_eq!(reply["dispatcher"]["stop_at_7d_percent"], Value::Null);
    assert_eq!(text_of(&vault, CONFIG_FILE), "dispatcher:\n  slots: 2\n");
}

#[test]
fn a_put_that_changes_nothing_writes_nothing() {
    let vault = vault_with(Some(CONFIG), None);

    let (_, changed) = write(
        Some(vault.path()),
        SettingsSection::Budget,
        &json!({ "dispatcher": { "slots": 5 }, "budget": { "learn": true, "max_utilization_5h": 0.8 } }),
    )
    .unwrap();

    assert!(!changed);
    assert_eq!(text_of(&vault, CONFIG_FILE), CONFIG);
}

#[test]
fn a_budget_put_without_a_file_starts_from_the_commented_defaults() {
    let vault = vault_with(None, None);

    write(
        Some(vault.path()),
        SettingsSection::Budget,
        &json!({ "dispatcher": { "slots": 1 } }),
    )
    .unwrap();

    assert!(text_of(&vault, CONFIG_FILE).contains("# Model policy"));
    assert_eq!(config::load(vault.path()).dispatcher.slots, 1);
}

#[test]
fn every_refused_budget_value_is_reported_with_its_path() {
    let vault = vault_with(Some(CONFIG), None);
    let body = json!({
        "budget": {
            "per_ticket": { "code": "lots", "art": -1, "bogus": 1 },
            "max_utilization_5h": 80,
            "unknown_policy": "maybe",
            "pixellab": { "per_ticket": 1.5 },
        },
        "dispatcher": {
            "slots": 0,
            "stop_at_7d_percent": 150,
            "night": { "start": "25:00", "heavy_window_minutes": 0, "enabled": "yes" },
        },
        "other": 1,
    });

    let paths = paths_of(write(Some(vault.path()), SettingsSection::Budget, &body));

    assert_reported(
        &paths,
        &[
            "budget.per_ticket.code",
            "budget.per_ticket.art",
            "budget.per_ticket.bogus",
            "budget.max_utilization_5h",
            "budget.unknown_policy",
            "budget.pixellab.per_ticket",
            "dispatcher.slots",
            "dispatcher.stop_at_7d_percent",
            "dispatcher.night.start",
            "dispatcher.night.heavy_window_minutes",
            "dispatcher.night.enabled",
            "other",
        ],
    );
    assert_eq!(text_of(&vault, CONFIG_FILE), CONFIG);
}

#[test]
fn a_config_file_that_is_not_yaml_is_a_conflict_not_an_overwrite() {
    let vault = vault_with(Some("dispatcher: [unclosed\n"), None);

    let outcome = write(
        Some(vault.path()),
        SettingsSection::Budget,
        &json!({ "dispatcher": { "slots": 2 } }),
    );

    assert!(matches!(
        outcome,
        Err(SettingsFailure::Api(ApiStatus::Conflict, _))
    ));
    assert_eq!(text_of(&vault, CONFIG_FILE), "dispatcher: [unclosed\n");
}

#[test]
fn a_flow_style_section_is_rewritten_from_the_parsed_document() {
    let vault = vault_with(Some("budget: { learn: true }\n"), None);

    write(
        Some(vault.path()),
        SettingsSection::Budget,
        &json!({ "budget": { "pixellab": { "min_reserve": 3 } } }),
    )
    .unwrap();

    let loaded = config::load(vault.path());
    assert_eq!(loaded.budget.pixellab.min_reserve, 3.0);
    assert!(loaded.budget.learn);
}

#[test]
fn routing_round_trips_and_a_put_of_the_same_content_leaves_the_file_alone() {
    let vault = vault_with(None, Some(ROUTING));
    let current = read(Some(vault.path()), SettingsSection::Routing).unwrap();

    assert_eq!(current["rules"].as_array().unwrap().len(), 10);
    assert_eq!(current["rules"][0]["match"]["labels"][0], "pixelart");
    assert_eq!(current["rules"][0]["service"], "pixelhood-art");
    assert_eq!(current["repos"]["pixelhood-bug"]["track"], "bug");
    assert_eq!(current["repos"]["pixelhood-art"]["flow"], "game-art");
    assert_eq!(current["defaults"]["track"], "standard");

    let (_, changed) = write(Some(vault.path()), SettingsSection::Routing, &current).unwrap();

    assert!(!changed);
    assert_eq!(text_of(&vault, ROUTING_FILE), ROUTING);
}

#[test]
fn a_repo_entry_with_every_field_can_be_read_and_put_back() {
    let text = "repos:\n  svc: { template: dev, track: bug, flow: game-map, route: map, test_flow: map-test }\n";
    let vault = vault_with(None, Some(text));
    let current = read(Some(vault.path()), SettingsSection::Routing).unwrap();
    assert_eq!(current["repos"]["svc"]["test_flow"], "map-test");

    let (_, changed) = write(Some(vault.path()), SettingsSection::Routing, &current).unwrap();

    assert!(!changed);
    assert_eq!(text_of(&vault, ROUTING_FILE), text);
}

#[test]
fn a_routing_put_replaces_the_given_sections_only() {
    let vault = vault_with(None, Some(ROUTING));
    let body = json!({
        "repos": { "pixelhood-code": { "route": "code", "flow": "game-code-fast", "track": "quick" } },
        "rules": [ { "match": { "label": "bug" }, "route": "pixelhood-code" } ],
    });

    let (reply, changed) = write(Some(vault.path()), SettingsSection::Routing, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["repos"].as_object().unwrap().len(), 1);
    assert_eq!(reply["repos"]["pixelhood-code"]["flow"], "game-code-fast");
    assert_eq!(reply["rules"][0]["service"], "pixelhood-code");
    assert_eq!(reply["defaults"]["track"], "standard");
    assert!(text_of(&vault, ROUTING_FILE).starts_with("# TODO/routing.yaml for PixelHood"));
    assert_eq!(
        config::load_routing(vault.path()).flow_for("pixelhood-code"),
        Some("game-code-fast")
    );
}

#[test]
fn every_refused_routing_value_is_reported_with_its_path() {
    let vault = vault_with(None, Some(ROUTING));
    let body = json!({
        "defaults": { "track": "slow", "color": "red" },
        "rules": [
            { "match": {}, "service": "a" },
            { "match": { "labels": [], "summary_regex": "(", "colour": 1 }, "service": "a" },
            { "match": { "label": "x" } },
            { "match": { "label": "x" }, "service": "a", "route": "b" },
            "text",
        ],
        "repos": {
            "ok": { "route": "code" },
            "bad": { "route": "sound", "track": "fast", "flow": "", "mystery": 1 },
            "worse": 3,
        },
        "extra": 1,
    });

    let paths = paths_of(write(Some(vault.path()), SettingsSection::Routing, &body));

    assert_reported(
        &paths,
        &[
            "defaults.track",
            "defaults.color",
            "rules[0].match",
            "rules[1].match.labels",
            "rules[1].match.summary_regex",
            "rules[1].match.colour",
            "rules[2].service",
            "rules[3].route",
            "rules[4]",
            "repos.bad.route",
            "repos.bad.track",
            "repos.bad.flow",
            "repos.bad.mystery",
            "repos.worse",
            "extra",
        ],
    );
    assert_eq!(text_of(&vault, ROUTING_FILE), ROUTING);
}

#[test]
fn a_routing_file_with_an_entry_that_does_not_load_is_neither_read_nor_rewritten() {
    let text = "repos:\n  good: { template: dev }\n  bad: { track: 12 }\n";
    let vault = vault_with(None, Some(text));
    let body = json!({ "repos": { "new": { "template": "dev" } } });

    let outcomes = [
        read(Some(vault.path()), SettingsSection::Routing).map(|_| ()),
        write(Some(vault.path()), SettingsSection::Routing, &body).map(|_| ()),
    ];

    for outcome in outcomes {
        assert!(
            matches!(&outcome, Err(SettingsFailure::Api(ApiStatus::Conflict, _))),
            "{outcome:?}"
        );
    }
    assert_eq!(text_of(&vault, ROUTING_FILE), text);
}

#[test]
fn a_routing_put_creates_the_missing_file() {
    let vault = vault_with(None, None);

    write(
        Some(vault.path()),
        SettingsSection::Routing,
        &json!({ "repos": { "svc": { "template": "dev" } }, "rules": [] }),
    )
    .unwrap();

    assert_eq!(
        config::load_routing(vault.path()).template_for("svc"),
        Some("dev")
    );
}

#[test]
fn the_model_policy_is_read_replaced_and_dropped() {
    let vault = vault_with(Some(CONFIG), None);
    let read_back = read(Some(vault.path()), SettingsSection::Models).unwrap();
    assert_eq!(read_back["models"], json!({}));
    assert_eq!(
        read_back["routes"],
        json!(["code", "art", "map", "doc", "audio"])
    );
    assert_eq!(
        read_back["tiers"],
        json!(["low", "medium", "high", "fabulous"])
    );
    assert!(read_back["stages"]
        .as_array()
        .unwrap()
        .contains(&json!("verdict")));

    let body = json!({ "models": { "code": { "report": "haiku", "review": "sonnet" }, "art": { "review": "opus" } } });
    let (reply, changed) = write(Some(vault.path()), SettingsSection::Models, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["models"]["code"]["report"], "low");
    assert_eq!(
        load_policy(&todo_file(vault.path(), CONFIG_FILE).unwrap()).len(),
        2
    );
    let text = text_of(&vault, CONFIG_FILE);
    assert!(text.contains("# aidp ticket dispatcher configuration"));
    assert!(text.contains("dispatcher_extra_note: kept"));
    assert_eq!(config::load(vault.path()).dispatcher.slots, 5);

    let (_, changed_again) = write(Some(vault.path()), SettingsSection::Models, &body).unwrap();
    assert!(!changed_again);

    let (cleared, _) = write(
        Some(vault.path()),
        SettingsSection::Models,
        &json!({ "models": {} }),
    )
    .unwrap();
    assert_eq!(cleared["models"], json!({}));
    assert!(!text_of(&vault, CONFIG_FILE).contains("\nmodels:"));
}

#[test]
fn every_refused_model_value_is_reported_with_its_path() {
    let vault = vault_with(Some(CONFIG), None);
    let body = json!({ "models": { "code": { "report": "gpt", "bad stage": "haiku" }, "sound": { "x": "haiku" }, "doc": 3 } });

    let paths = paths_of(write(Some(vault.path()), SettingsSection::Models, &body));

    assert_reported(
        &paths,
        &[
            "models.code.report",
            "models.code.bad stage",
            "models.sound",
            "models.doc",
        ],
    );
    assert_eq!(
        paths_of(write(
            Some(vault.path()),
            SettingsSection::Models,
            &json!({})
        )),
        ["models"]
    );
}

#[test]
fn a_missing_vault_is_a_configuration_error() {
    let outcome = write(None, SettingsSection::Budget, &json!({}));

    assert!(matches!(
        outcome,
        Err(SettingsFailure::Api(ApiStatus::Config, _))
    ));
}

#[test]
fn only_the_four_sections_are_routed() {
    assert_eq!(
        SettingsSection::parse("routing"),
        Some(SettingsSection::Routing)
    );
    assert_eq!(
        SettingsSection::parse("budget"),
        Some(SettingsSection::Budget)
    );
    assert_eq!(
        SettingsSection::parse("models"),
        Some(SettingsSection::Models)
    );
    assert_eq!(
        SettingsSection::parse("system"),
        Some(SettingsSection::System)
    );
    assert_eq!(SettingsSection::parse("unknown"), None);
}

#[test]
fn a_system_get_on_a_fresh_vault_gives_the_defaults_twice() {
    let vault = vault_with(None, None);

    let body = read(Some(vault.path()), SettingsSection::System).unwrap();

    let defaults = serde_json::to_value(SystemSettings::default()).unwrap();
    assert_eq!(body["system"], defaults);
    assert_eq!(body["defaults"], defaults);
}

#[test]
fn a_system_put_merges_two_sections_and_keeps_the_rest_of_the_file() {
    let vault = vault_with(Some(CONFIG), None);
    let budget_before = read(Some(vault.path()), SettingsSection::Budget).unwrap();
    let body = json!({ "system": {
        "network": { "connect_timeout_seconds": 7 },
        "memory": { "source_weights": { "code": 0.25 } },
    }});

    let (reply, changed) = write(Some(vault.path()), SettingsSection::System, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["system"]["network"]["connect_timeout_seconds"], 7);
    assert_eq!(reply["system"]["memory"]["source_weights"]["code"], 0.25);
    assert_eq!(reply["reloadRequired"], true);
    let defaults = serde_json::to_value(SystemSettings::default()).unwrap();
    assert_eq!(reply["system"]["gateway"], defaults["gateway"]);
    assert_eq!(
        reply["system"]["memory"]["source_weights"]["doc"],
        defaults["memory"]["source_weights"]["doc"]
    );
    assert_eq!(
        read(Some(vault.path()), SettingsSection::System).unwrap()["system"],
        reply["system"]
    );
    assert_eq!(
        read(Some(vault.path()), SettingsSection::Budget).unwrap(),
        budget_before
    );
    assert_eq!(
        aidp_core::settings::current()
            .network
            .connect_timeout_seconds,
        7
    );
}

#[test]
fn a_system_put_with_an_unknown_field_is_refused_and_writes_nothing() {
    let vault = vault_with(Some(CONFIG), None);
    let before = text_of(&vault, CONFIG_FILE);
    let body = json!({ "system": { "network": { "nope": 1 }, "bogus": {} } });

    let paths = paths_of(write(Some(vault.path()), SettingsSection::System, &body));

    assert_reported(&paths, &["network.nope", "bogus"]);
    assert_eq!(text_of(&vault, CONFIG_FILE), before);
}

#[test]
fn a_system_put_with_a_wrong_type_is_refused() {
    let vault = vault_with(Some(CONFIG), None);
    let body = json!({ "system": { "network": { "connect_timeout_seconds": "slow" } } });

    assert_eq!(
        paths_of(write(Some(vault.path()), SettingsSection::System, &body)),
        ["system"]
    );
}

fn refused_system_put(system: Value, expected: &[(&str, &str)]) {
    let vault = vault_with(Some(CONFIG), None);
    let before = text_of(&vault, CONFIG_FILE);
    let outcome = write(
        Some(vault.path()),
        SettingsSection::System,
        &json!({ "system": system }),
    );
    match outcome {
        Err(SettingsFailure::Issues(issues)) => {
            let found: Vec<(String, String)> =
                issues.into_iter().map(|i| (i.path, i.message)).collect();
            for (path, message) in expected {
                assert!(
                    found.iter().any(|(p, m)| p == path && m == message),
                    "missing {path} in {found:?}"
                );
            }
        }
        other => panic!("expected issues, got {other:?}"),
    }
    assert_eq!(text_of(&vault, CONFIG_FILE), before);
}

/// Without the programs guard the put would be accepted and write `powershell` as git.
#[test]
fn a_changed_programs_value_is_read_only() {
    refused_system_put(
        json!({ "programs": { "git": "powershell", "gh": "gh" } }),
        &[("programs.git", "read-only over HTTP: edit config.yaml")],
    );
}

/// Echoing the current programs object is accepted.
#[test]
fn an_unchanged_programs_object_is_accepted() {
    let vault = vault_with(Some(CONFIG), None);
    let current = read(Some(vault.path()), SettingsSection::System).unwrap();
    let body = json!({ "system": {
        "programs": current["system"]["programs"],
        "network": { "connect_timeout_seconds": 5 },
    }});

    let (reply, changed) = write(Some(vault.path()), SettingsSection::System, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["system"]["programs"], current["system"]["programs"]);
}

/// Model names must not be usable as options; without the check `-x` reaches argv.
#[test]
fn agent_model_names_are_checked() {
    for bad in ["", "  ", "-x", "a b", "a\u{7}b"] {
        refused_system_put(
            json!({ "agents": { "pr_fix_model": bad, "distill_model": bad } }),
            &[
                ("agents.pr_fix_model", MESSAGE_MODEL_NAME),
                ("agents.distill_model", MESSAGE_MODEL_NAME),
            ],
        );
    }
}

/// The embedding model is a folder name.
#[test]
fn the_embedding_model_must_be_a_folder_name() {
    for bad in ["../x", "a/b", "a\\b", "c:x", ".", "..", "-m"] {
        refused_system_put(
            json!({ "agents": { "embedding_model": bad } }),
            &[("agents.embedding_model", MESSAGE_FOLDER_NAME)],
        );
    }
}

/// Negative numbers and out-of-range ratios are refused.
#[test]
fn negative_numbers_and_bad_ratios_are_refused() {
    refused_system_put(
        json!({
            "network": { "connect_timeout_seconds": -1 },
            "memory": { "source_weights": { "code": -0.5 }, "mmr_lambda": 1.5, "dedup_similarity": -0.1 },
            "doctor_tuning": { "min_confidence": 2 },
        }),
        &[
            ("network.connect_timeout_seconds", MESSAGE_NEGATIVE),
            ("memory.source_weights.code", MESSAGE_NEGATIVE),
            ("memory.mmr_lambda", MESSAGE_RATIO),
            ("memory.dedup_similarity", MESSAGE_NEGATIVE),
            ("doctor_tuning.min_confidence", MESSAGE_RATIO),
        ],
    );
}

/// A value above its range is refused with the maximum named and the file is untouched; unchecked, the file would carry u64::MAX.
#[test]
fn a_value_above_its_range_is_refused() {
    refused_system_put(
        json!({
            "gateway": { "action_timeout_seconds": u64::MAX },
            "agents": { "hook_deadline_seconds": 86400 },
            "memory": { "source_weights": { "code": 1001 }, "hook_k": 10001 },
        }),
        &[
            ("gateway.action_timeout_seconds", "must be at most 604800"),
            ("agents.hook_deadline_seconds", "must be at most 30"),
            ("memory.source_weights.code", "must be at most 1000"),
            ("memory.hook_k", "must be at most 10000"),
        ],
    );
}

/// One below-minimum value per family is refused with its floor named and the file stays as it was; unchecked, the put stores 0, 1 or 2.
#[test]
fn a_value_below_its_minimum_is_refused() {
    refused_system_put(
        json!({
            "gateway": { "max_live_sessions": 0, "action_timeout_seconds": 4 },
            "memory": { "max_file_bytes": 2, "markdown_max_chars": 199, "busy_timeout_ms": 1, "vector_cache_max_bytes": 5 },
            "network": { "connect_timeout_seconds": 1, "read_timeout_seconds": 1, "long_read_timeout_seconds": 29 },
            "agents": { "distill_timeout_seconds": 1 },
        }),
        &[
            ("gateway.max_live_sessions", "must be at least 1"),
            ("gateway.action_timeout_seconds", "must be at least 5"),
            ("memory.max_file_bytes", "must be at least 65536"),
            ("memory.markdown_max_chars", "must be at least 200"),
            ("memory.busy_timeout_ms", "must be at least 100"),
            ("memory.vector_cache_max_bytes", "must be at least 1048576"),
            ("network.connect_timeout_seconds", "must be at least 2"),
            ("network.read_timeout_seconds", "must be at least 5"),
            ("network.long_read_timeout_seconds", "must be at least 30"),
            ("agents.distill_timeout_seconds", "must be at least 5"),
        ],
    );
}

/// The retention days accept 0 (never purge) and refuse more than 36500; unchecked, a stored 0 would read as 1.
#[test]
fn the_retention_days_accept_zero_and_refuse_the_excess() {
    let vault = vault_with(Some(CONFIG), None);
    let (body, _) = write(
        Some(vault.path()),
        SettingsSection::System,
        &json!({ "system": { "gateway": { "detail_retention_days": 0 } } }),
    )
    .unwrap();
    assert_eq!(body["system"]["gateway"]["detail_retention_days"], 0);
    assert_eq!(
        body["limits"]["gateway"]["detail_retention_days"],
        json!({ "min": 0, "max": 36500 })
    );
    refused_system_put(
        json!({ "gateway": { "detail_retention_days": 36501 } }),
        &[("gateway.detail_retention_days", "must be at most 36500")],
    );
}

/// An overlap that does not fit below the merged chunk size is refused; the file and the stored chunk size are untouched.
#[test]
fn an_overlap_not_below_the_chunk_size_is_refused() {
    refused_system_put(
        json!({ "memory": { "markdown_max_chars": 300, "markdown_overlap_chars": 300 } }),
        &[(
            "memory.markdown_overlap_chars",
            "must be smaller than markdown_max_chars",
        )],
    );
    refused_system_put(
        json!({ "memory": { "markdown_overlap_chars": 1200 } }),
        &[(
            "memory.markdown_overlap_chars",
            "must be smaller than markdown_max_chars",
        )],
    );
}

/// The reply shows what is in force: a stored 0 reads as 1, and a typo is listed under `unknown`.
#[test]
fn a_system_get_reports_the_effective_values_and_the_unknown_keys() {
    let vault = vault_with(
        Some("gateway:\n  max_live_sessions: 0\n  max_live_sesions: 5\nmemory:\n  max_file_bytes: 2\n"),
        None,
    );

    let body = read(Some(vault.path()), SettingsSection::System).unwrap();

    assert_eq!(body["system"]["gateway"]["max_live_sessions"], 1);
    assert_eq!(body["system"]["memory"]["max_file_bytes"], 65536);
    assert_eq!(body["unknown"], json!(["gateway.max_live_sesions"]));
    let clean = vault_with(None, None);
    assert_eq!(
        read(Some(clean.path()), SettingsSection::System).unwrap()["unknown"],
        json!([])
    );
}

/// The reply lists the range of numeric settings, equal to what the accessors enforce.
#[test]
fn the_limits_object_matches_the_accessor_bounds() {
    let vault = vault_with(Some(CONFIG), None);

    let body = read(Some(vault.path()), SettingsSection::System).unwrap();

    assert_eq!(
        body["limits"]["gateway"]["action_timeout_seconds"],
        json!({ "min": 5, "max": 604800 })
    );
    assert_eq!(
        body["limits"]["agents"]["hook_deadline_seconds"],
        json!({ "min": 1, "max": 30 })
    );
    assert_eq!(
        body["limits"]["memory"]["source_weights"]["ticket"],
        json!({ "min": 0.0, "max": 1000.0 })
    );
    assert!(body["limits"].get("programs").is_none());
    assert!(body["limits"]["agents"].get("embedding_model").is_none());
    let huge = SystemSettings {
        gateway: aidp_core::models::gateway_config::GatewayConfig {
            action_timeout_seconds: u64::MAX,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        huge.gateway.action_timeout().as_secs(),
        body["limits"]["gateway"]["action_timeout_seconds"]["max"]
            .as_u64()
            .unwrap()
    );
}

/// Changing the embedding model asks for a restart; without the check the reply says false.
#[test]
fn an_embedding_model_change_requires_a_reload() {
    let vault = vault_with(Some(CONFIG), None);
    let body = json!({ "system": { "agents": { "embedding_model": "other-model" } } });

    let (reply, changed) = write(Some(vault.path()), SettingsSection::System, &body).unwrap();

    assert!(changed);
    assert_eq!(reply["reloadRequired"], true);
    let body = json!({ "system": { "agents": { "distill_model": "opus" } } });
    let (reply, _) = write(Some(vault.path()), SettingsSection::System, &body).unwrap();
    assert_eq!(reply["reloadRequired"], false);
}

#[test]
fn a_state_database_without_a_directory_fails_instead_of_reading_the_working_directory() {
    let vault = TempWorkspace::new("settings-no-directory");
    let database = aidp_state::db::StateDb::open_in_memory().unwrap();
    aidp_state::vault_binding::bind_vault(vault.path(), std::sync::Arc::new(database));

    let outcome = read(Some(vault.path()), SettingsSection::Budget);

    aidp_state::vault_binding::unbind_vault(vault.path());
    match outcome {
        Err(SettingsFailure::Api(ApiStatus::Internal, message)) => assert_eq!(
            message,
            "this state database has no directory for config files"
        ),
        other => panic!("expected an internal failure, got {other:?}"),
    }
}
