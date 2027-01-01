use super::*;
use aidp_gateway_base::models::constants::mcp_configuration::{INVALID_ID, UNKNOWN_REFERENCE};
use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use std::collections::BTreeMap;

const CONFIGURATION_ID: &str = "ada";
const ENVIRONMENT_KEY: &str = "MCP_PRIVATE_VALUE";
const FIRST_SECRET: &str = "first-private-value";
const NEXT_SECRET: &str = "next-private-value";
const INVALID_CONFIGURATION_ID: &str = "private/value";

fn configuration(secret: &str) -> McpConfiguration {
    McpConfiguration {
        servers: Vec::new(),
        environment: BTreeMap::from([(ENVIRONMENT_KEY.to_string(), secret.to_string())]),
    }
}

#[test]
fn replacement_preserves_existing_launch_snapshot() {
    let registry = McpConfigurationRegistry::default();
    registry
        .upsert(CONFIGURATION_ID.to_string(), configuration(FIRST_SECRET))
        .unwrap();
    let existing = registry.resolve(Some(CONFIGURATION_ID)).unwrap().unwrap();
    registry
        .upsert(CONFIGURATION_ID.to_string(), configuration(NEXT_SECRET))
        .unwrap();
    let next = registry.resolve(Some(CONFIGURATION_ID)).unwrap().unwrap();
    assert_eq!(existing.environment[ENVIRONMENT_KEY], FIRST_SECRET);
    assert_eq!(next.environment[ENVIRONMENT_KEY], NEXT_SECRET);
    assert!(!Arc::ptr_eq(&existing, &next));
}

#[test]
fn unavailable_reference_never_falls_back_to_ambient_configuration() {
    let registry = McpConfigurationRegistry::default();
    assert!(registry.resolve(None).unwrap().is_none());
    let error = registry.resolve(Some(CONFIGURATION_ID)).unwrap_err();
    assert_eq!(error.to_string(), UNKNOWN_REFERENCE);
}

#[test]
fn invalid_identifier_is_refused_without_echoing_values() {
    let registry = McpConfigurationRegistry::default();
    let error = registry
        .upsert(
            INVALID_CONFIGURATION_ID.to_string(),
            configuration(FIRST_SECRET),
        )
        .unwrap_err();
    assert_eq!(error.to_string(), INVALID_ID);
    assert!(registry.resolve(Some(INVALID_CONFIGURATION_ID)).is_err());
}

#[test]
fn a_refused_configuration_says_which_server_and_rule() {
    let mut refused = configuration(FIRST_SECRET);
    refused.servers = serde_json::from_value(serde_json::json!([
        { "name": "a", "transport": "stdio" }
    ]))
    .unwrap();
    let error = McpConfigurationRegistry::default()
        .upsert(CONFIGURATION_ID.to_string(), refused)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid MCP configuration: server `a` needs `command`"
    );
}

#[test]
fn a_refusal_is_typed_and_invalid() {
    let error = McpConfigurationRegistry::default()
        .resolve(Some(CONFIGURATION_ID))
        .unwrap_err();
    let carried = error.downcast_ref::<CarriedError>().unwrap();
    assert!(matches!(
        carried.downcast_ref(),
        Some(McpConfigError::UnknownReference)
    ));
    assert_eq!(carried.kind(), ErrorKind::Invalid);
}
