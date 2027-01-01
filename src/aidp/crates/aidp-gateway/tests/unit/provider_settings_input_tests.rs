use super::*;
use aidp_gateway_base::models::enums::provider_settings_failure::ProviderSettingsFailure;
use aidp_gateway_base::models::setting_issue::SettingIssue;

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
        "GIT_AUTH_HEADER",
        "AWS_CREDENTIALS",
        "SESSION_COOKIE",
        "GITHUB_PAT",
        "DB_PASS",
    ] {
        assert!(is_secret_name(name), "{name} must be secret");
    }
    for name in [
        "ANTHROPIC_BASE_URL",
        "GOOGLE_GENAI_USE_GCA",
        "HOME",
        "PATH",
        "",
    ] {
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
    let prepared = prepare(&request(REQUEST_VALID), &current()).unwrap();
    let document = &prepared.document;
    assert_eq!(document["vault"], "D:/vault");
    assert_eq!(document["notifications"]["channel"], "general");
    assert_eq!(document["providers"]["default"], "auto");
    assert_eq!(
        document["providers"]["claude"]["models"]["high"],
        "claude-opus-5-5"
    );
    assert_eq!(
        document["providers"]["free"]["env"]["ANTHROPIC_BASE_URL"],
        "http://127.0.0.1:4100"
    );
    assert_eq!(document["providers"]["gemini"]["runner"], "gemini");
    assert_eq!(document["routing"]["max_utilization"], 0.9);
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
    let prepared = prepare(&request(REQUEST_VALID), &current()).unwrap();
    assert_eq!(
        prepared.document["providers"]["free"]["env"][TOKEN_NAME],
        STORED_SECRET
    );
    assert_eq!(
        prepared.config.entries["free"]
            .env
            .get(TOKEN_NAME)
            .map(String::as_str),
        Some(STORED_SECRET)
    );
}

#[test]
fn a_variable_left_out_is_removed() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[1].env.truncate(1);
    let prepared = prepare(&sent, &current()).unwrap();
    assert!(prepared.document["providers"]["free"]["env"]
        .get(TOKEN_NAME)
        .is_none());
}

#[test]
fn an_empty_claude_entry_is_not_written() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[0].models.clear();
    let prepared = prepare(&sent, &current()).unwrap();
    assert!(prepared.document["providers"].get("claude").is_none());
}

#[test]
fn keep_without_a_stored_value_is_refused_at_its_path() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[2].env[0].value = None;
    sent.providers[2].env[0].keep = true;
    let issues = issues_of(prepare(&sent, &current()).unwrap_err());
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
    let issues = issues_of(prepare(&request(REQUEST_INVALID), &current()).unwrap_err());
    let paths: Vec<&str> = issues.iter().map(|issue| issue.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "providers.0.id",
            "providers.free.runner",
            "providers.free.env.A B",
            "providers.gemini.id",
            "routing.cooldownMinutes",
            "routing.rules.0.when.colour",
            "routing.rules.0.when.min_prompt_chars",
            "routing.rules.1.name",
        ]
    );
    assert_eq!(
        issues[1].message,
        "unknown runner, use claude or gemini or antigravity or hermes"
    );
}

#[test]
fn a_body_the_config_refuses_is_refused_with_the_config_message_and_no_echoed_value() {
    for (patch, expected) in [
        (serde_json::json!({ "default": "nope" }), "nope"),
        (
            serde_json::json!({ "routing": { "default": ["ghost"] } }),
            "ghost",
        ),
        (
            serde_json::json!({ "routing": { "default": ["claude"], "maxUtilization": 1.5 } }),
            "max_utilization",
        ),
        (
            serde_json::json!({ "routing": { "rules": [{ "name": "r", "use": [] }] } }),
            "empty `use` chain",
        ),
        (
            serde_json::json!({ "providers": [{ "id": "auto", "runner": "claude" }] }),
            "reserved",
        ),
        (
            serde_json::json!({ "providers": [{ "id": "claude", "env": [{ "name": "A", "value": "sk-leaky" }] }] }),
            "built-in",
        ),
        (
            serde_json::json!({ "providers": [{ "id": "x", "runner": "claude", "env": [{ "name": "A", "value": "sk-leaky" }], "envFrom": [{ "name": "A", "source": "B" }] }] }),
            "`env` and `env_from`",
        ),
    ] {
        let sent: ProviderSettingsRequest = serde_json::from_value(patch).unwrap();
        let issues = issues_of(prepare(&sent, &current()).unwrap_err());
        assert_eq!(issues.len(), 1, "{expected}");
        assert!(issues[0].message.contains(expected), "{issues:?}");
        assert!(!issues[0].message.contains("sk-leaky"));
    }
}

#[test]
fn env_from_is_written_in_the_file_shape_and_kept_when_the_body_leaves_it_out() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[1].env.truncate(1);
    sent.providers[1].env_from = Some(vec![
        crate::models::provider_env_from_input::ProviderEnvFromInput {
            name: TOKEN_NAME.to_string(),
            source: "FREE_LLM_KEY".to_string(),
        },
    ]);
    let prepared = prepare(&sent, &current()).unwrap();
    assert_eq!(
        prepared.document["providers"]["free"]["env_from"],
        serde_json::json!({ TOKEN_NAME: "FREE_LLM_KEY" })
    );
    let mut without = request(REQUEST_VALID);
    without.providers[1].env.truncate(1);
    let kept = prepare(&without, &prepared.document).unwrap();
    assert_eq!(
        kept.document["providers"]["free"]["env_from"],
        serde_json::json!({ TOKEN_NAME: "FREE_LLM_KEY" })
    );
}

#[test]
fn a_bad_env_from_name_is_refused_at_its_path() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[1].env_from = Some(vec![
        crate::models::provider_env_from_input::ProviderEnvFromInput {
            name: "A".to_string(),
            source: "B C".to_string(),
        },
    ]);
    let issues = issues_of(prepare(&sent, &current()).unwrap_err());
    assert_eq!(
        issues,
        [SettingIssue::new(
            "providers.free.envFrom.A",
            "not a valid environment variable name"
        )]
    );
}

#[test]
fn the_claude_max_utilization_field_of_an_earlier_release_is_accepted_and_stored_under_the_new_name(
) {
    let body = serde_json::json!({
        "providers": [],
        "routing": { "default": ["claude"], "claudeMaxUtilization": 0.8 }
    });
    let prepared = prepare(&serde_json::from_value(body).unwrap(), &current()).unwrap();
    assert_eq!(prepared.document["routing"]["max_utilization"], 0.8);
    assert!(prepared.document["routing"]
        .get("claude_max_utilization")
        .is_none());
}

#[test]
fn a_loader_refusal_of_a_routing_field_is_reported_at_that_field() {
    for (routing, path) in [
        (
            serde_json::json!({ "default": ["claude"], "maxUtilization": 1.5 }),
            "routing.maxUtilization",
        ),
        (
            serde_json::json!({ "default": ["ghost"] }),
            "routing.default",
        ),
        (
            serde_json::json!({ "default": ["claude"], "rules": [{ "name": "a", "use": ["claude"] }, { "name": "r", "use": [] }] }),
            "routing.rules.1.use",
        ),
    ] {
        let body = serde_json::json!({ "providers": [], "routing": routing });
        let issues = issues_of(prepare(&request(&body.to_string()), &current()).unwrap_err());
        assert_eq!(issues[0].path, path, "{issues:?}");
    }
}

#[test]
fn legacy_model_keys_are_saved_under_the_tier_names_and_the_entry_is_kept() {
    let mut sent = request(REQUEST_VALID);
    sent.providers[0].models.clear();
    sent.providers[0]
        .models
        .insert("opus".to_string(), "claude-x".to_string());
    sent.providers[0]
        .models
        .insert("low".to_string(), "claude-y".to_string());
    let prepared = prepare(&sent, &current()).unwrap();
    let models = &prepared.document["providers"]["claude"]["models"];
    assert_eq!(models["high"], "claude-x");
    assert_eq!(models["low"], "claude-y");
    assert!(models.get("opus").is_none());
}
