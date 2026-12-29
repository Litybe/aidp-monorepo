use super::*;

const SESSION: &str = "session";
const BINARY: &str = "aidp";

#[test]
fn the_hub_is_bound_to_its_session_and_needs_a_binary() {
    let environment = [(AIDP_BIN_ENV.to_string(), BINARY.to_string())];

    let hub = configuration(&environment, SESSION, Path::new("work")).expect("hub");

    assert_eq!(hub.servers[0].name, SERVER_NAME);
    assert_eq!(
        hub.servers[0].args,
        ["mcp", "hub", SESSION_FLAG, SESSION, CWD_FLAG, "work"]
    );
    assert!(configuration(&[], SESSION, Path::new("work")).is_none());
}

#[test]
fn a_launch_with_its_own_mcp_settings_gets_no_hub() {
    assert!(wanted(&StartRequest::default()));
    assert!(!wanted(&StartRequest {
        strict_mcp_config: Some(true),
        ..StartRequest::default()
    }));
    assert!(!wanted(&StartRequest {
        mcp_servers: Some(Vec::new()),
        ..StartRequest::default()
    }));
}

#[test]
fn a_plan_session_only_searches_without_asking() {
    assert_eq!(allowed_tools(PermissionMode::Plan), [SEARCH_TOOL]);
    assert_eq!(allowed_tools(PermissionMode::AcceptEdits), ALLOWED_TOOLS);
}
