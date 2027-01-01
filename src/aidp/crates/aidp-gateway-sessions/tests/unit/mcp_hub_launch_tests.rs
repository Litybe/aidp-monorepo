use super::*;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as SERVER_NAME;
use aidp_agents::McpTransport;
use aidp_util::env::AIDP_BIN_ENV;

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
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
            strict_mcp_config: Some(true),
            ..Default::default()
        },
        ..StartRequest::default()
    }));
    assert!(!wanted(&StartRequest {
        limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
            mcp_servers: Some(Vec::new()),
            ..Default::default()
        },
        ..StartRequest::default()
    }));
}

#[test]
fn a_plan_session_only_searches_without_asking() {
    assert_eq!(allowed_tools(PermissionMode::Plan), [SEARCH_TOOL]);
    assert_eq!(allowed_tools(PermissionMode::AcceptEdits), ALLOWED_TOOLS);
}

fn server(name: &str, command: Option<&str>) -> (String, McpServerConfig) {
    let config = McpServerConfig {
        name: name.to_string(),
        transport: McpTransport::Stdio,
        url: None,
        headers: BTreeMap::new(),
        command: command.map(str::to_string),
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    (name.to_string(), config)
}

#[test]
fn a_switched_off_hub_plugs_the_active_allowed_and_valid_servers_in_directly() {
    let catalog = BTreeMap::from([
        server(SERVER_NAME, Some(BINARY)),
        server("web", Some(BINARY)),
        server("off", Some(BINARY)),
        server("limited", Some(BINARY)),
        server("broken", None),
    ]);
    let mut choice = McpSessionChoice {
        enabled: Some(
            [SERVER_NAME, "web", "limited", "broken"]
                .map(str::to_string)
                .into(),
        ),
        denied_tools: BTreeMap::from([("limited".to_string(), vec!["delete".to_string()])]),
        ..McpSessionChoice::default()
    };
    assert!(direct(&catalog, &choice).is_none());

    choice.enabled.as_mut().expect("list").remove(SERVER_NAME);
    let plugged = direct(&catalog, &choice).expect("direct");

    let names: Vec<_> = plugged.servers.iter().map(|server| &server.name).collect();
    assert_eq!(names, ["web"]);
    assert_eq!(
        direct_allowed_tools(&plugged, PermissionMode::AcceptEdits),
        ["mcp__web"]
    );
    assert!(direct_allowed_tools(&plugged, PermissionMode::Plan).is_empty());
    assert!(direct(&BTreeMap::new(), &choice)
        .expect("undeclared hub")
        .servers
        .is_empty());
}
