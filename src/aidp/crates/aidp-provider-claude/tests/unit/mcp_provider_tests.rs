use super::*;

const CONFIGURATION: &str = include_str!("../fixtures/mcp/configuration.json");
const SECRET: &str = "confidential-fixture-value";
const TOKEN_NAME: &str = "TOKEN";
const MISSING_PLACEHOLDER: &str = "${MISSING_TOKEN}";
const CONFIGURATION_DEBUG: &str = "McpConfiguration { <redacted> }";
const EXPECTED_HEADER: &str = "Bearer confidential-fixture-value";

fn configuration() -> McpConfiguration {
    serde_json::from_str(CONFIGURATION).unwrap()
}

#[test]
fn claude_configuration_keeps_every_literal_out_of_argv() {
    let (json, environment) = claude_configuration(&configuration(), 0).unwrap();
    assert!(!json.contains(SECRET));
    assert!(!json.contains(EXPECTED_HEADER));
    assert!(environment.values().any(|value| value == EXPECTED_HEADER));
    assert!(environment.values().any(|value| value == SECRET));
    assert!(!environment.contains_key(TOKEN_NAME));
}

#[test]
fn configuration_debug_output_hides_every_value() {
    assert_eq!(format!("{:?}", configuration()), CONFIGURATION_DEBUG);
    assert!(!format!("{:?}", configuration().servers).contains(SECRET));
}

#[test]
fn missing_variables_and_incoherent_fields_fail_without_values() {
    let mut configuration = configuration();
    configuration.servers[0].url = Some(MISSING_PLACEHOLDER.to_string());
    assert!(!configuration
        .validate()
        .unwrap_err()
        .to_string()
        .contains(MISSING_PLACEHOLDER));
    configuration.servers[0].url = Some(SECRET.to_string());
    assert!(!configuration
        .validate()
        .unwrap_err()
        .to_string()
        .contains(SECRET));
}
