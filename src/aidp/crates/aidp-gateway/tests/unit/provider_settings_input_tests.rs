use super::*;
use crate::models::enums::ProviderSettingsFailure;
use crate::models::setting_issue::SettingIssue;

const CURRENT: &str = include_str!("../fixtures/provider_settings/current.json");
const REQUEST_VALID: &str = include_str!("../fixtures/provider_settings/request_valid.json");
const REQUEST_INVALID: &str = include_str!("../fixtures/provider_settings/request_invalid.json");
const STORED_SECRET: &str = "stored-secret-value";
const TOKEN_NAME: &str = "ANTHROPIC_AUTH_TOKEN";

fn current() -> Value {
    serde_json::from_str(CURRENT).unwrap()
}

fn request(text: &str) -> ProviderSettingsRequest {
    serde_json::from_str(text).unwrap()
}

fn issues_of(failure: ProviderSettingsFailure) -> Vec<SettingIssue> {
    match failure {
        ProviderSettingsFailure::Invalid(issues) => issues,
        other => panic!("expected a refused body, got {other:?}"),
    }
}

#[test]
fn a_name_is_secret_when_it_holds_token_key_secret_or_password_in_any_case() {
    for name in [
        "ANTHROPIC_AUTH_TOKEN",
        "anthropic_api_key",
        "Client_Secret",
        "DB_PASSWORD",
        "MYTOKENX",
    ] {
        assert!(is_secret_name(name), "{name} must be secret");
    }
    for name in ["ANTHROPIC_BASE_URL", "GOOGLE_GENAI_USE_GCA", "HOME", ""] {
        assert!(!is_secret_name(name), "{name} must not be secret");
    }
}

#[test]
fn redaction_replaces_every_quoted_run() {
    assert_eq!(
        redact_quoted("invalid type: string \"sk-123\", expected a map at \"x\""),
        "invalid type: string \"…\", expected a map at \"…\""
    );
    assert_eq!(redact_quoted("no quote"), "no quote");
}

#[test]
fn a_secret_value_is_refused_off_loopback_and_keep_is_not() {
    let sent = request(REQUEST_VALID);
    assert_eq!(refuse_remote_secrets(&sent, false), Ok(()));
    assert_eq!(refuse_remote_secrets(&sent, true), Ok(()));
    let mut with_value = sent.clone();
    with_value.providers[1].env[1].keep = false;
    with_value.providers[1].env[1].value = Some("new-secret".to_string());
    assert_eq!(
        refuse_remote_secrets(&with_value, false),
        Err(ProviderSettingsFailure::SecretFromRemote)
    );
    assert_eq!(refuse_remote_secrets(&with_value, true), Ok(()));
}

#[test]
fn a_valid_body_replaces_providers_and_routing_and_keeps_the_other_keys() {
    let prepared = prepare(
        &RunnerRegistry::builtin(),
        &request(REQUEST_VALID),
        &current(),
    )
    .unwrap();
    let document = &prepared.document;
    assert_eq!(document["vault"], "D:/vault");
    assert_eq!(document["notifications"]["channel"], "general");
    assert_eq!(document["providers"]["default"], "auto");
    assert_eq!(
        document["providers"]["claude"]["models"]["opus"],
        "claude-opus-5-5"
    );
    assert_eq!(
        document["providers"]["free"]["env"]["ANTHROPIC_BASE_URL"],
        "http://127.0.0.1:4100"
    );
    assert_eq!(document["providers"]["gemini"]["runner"], "gemini");
    assert_eq!(document["routing"]["claude_max_utilization"], 0.9);
    assert_eq!(document["routing"]["cooldown_minutes"], 45);
    assert_eq!(
        document["routing"]["rules"][0]["when"],
        serde_json::json!({ "kinds": ["stage"], "min_prompt_chars": 60000 })
    );
    assert_eq!(prepared.config.default.as_deref(), Some("auto"));
    assert_eq!(
        prepared.config.routing.default,
        ["gemini", "free", "claude"]
    );
}

#[test]
fn keep_takes_the_stored_value_of_the_same_provider() {
    let prepared = prepare(
        &RunnerRegistry::builtin(),
        &request(REQUEST_VALID),
        &current(),
    )
    .unwrap();
    assert_eq!(
        prepared.document["providers"]["free"]["env"][TOKEN_NAME],
        STORED_SECRET
    );
    assert_eq!(
        prepared
            .config
            .env_for("free")
            .get(TOKEN_NAME)
            .map(String::as_str),
        Some(STORED_SECRET)
    );
}

#[test]
fn a_variable_left_out_is_removed() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[1].env.truncate(1);
    let prepared = prepare(&RunnerRegistry::builtin(), &sent, &current()).unwrap();
    assert!(prepared.document["providers"]["free"]["env"]
        .get(TOKEN_NAME)
        .is_none());
}

#[test]
fn an_empty_claude_entry_is_not_written() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[0].models.clear();
    let prepared = prepare(&RunnerRegistry::builtin(), &sent, &current()).unwrap();
    assert!(prepared.document["providers"].get("claude").is_none());
}

#[test]
fn keep_without_a_stored_value_is_refused_at_its_path() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[2].env[0].value = None;
    sent.providers[2].env[0].keep = true;
    let issues = issues_of(prepare(&RunnerRegistry::builtin(), &sent, &current()).unwrap_err());
    assert_eq!(
        issues,
        [SettingIssue::new(
            "providers.gemini.env.GOOGLE_GENAI_USE_GCA",
            "no stored value to keep"
        )]
    );
}

#[test]
fn a_refused_body_names_every_field_at_fault() {
    let issues = issues_of(
        prepare(
            &RunnerRegistry::builtin(),
            &request(REQUEST_INVALID),
            &current(),
        )
        .unwrap_err(),
    );
    let paths: Vec<&str> = issues.iter().map(|issue| issue.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "providers.0.id",
            "providers.auto.id",
            "providers.free.runner",
            "providers.free.env.A B",
            "providers.gemini.id",
            "default",
            "routing.default",
            "routing.claudeMaxUtilization",
            "routing.cooldownMinutes",
            "routing.rules.0.use",
            "routing.rules.0.when.colour",
            "routing.rules.0.when.min_prompt_chars",
            "routing.rules.1.name",
            "routing.rules.1.use",
        ]
    );
    assert_eq!(
        issues[2].message,
        "unknown runner `codex`, use claude or gemini"
    );
}
