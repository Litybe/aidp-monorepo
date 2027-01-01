use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::Value;
use std::collections::BTreeMap;

const NAME: &str = "github";
const SECRET: &str = "ghp_private_value";
const TOKEN_KEY: &str = "TOKEN";
const COMMAND: &str = "npx";
const URL: &str = "https://example.com/mcp";
const UNKNOWN_TYPE: &str = "local";

fn stdio_request(secret: &str) -> McpServerUpsertRequest {
    McpServerUpsertRequest {
        transport: Some(McpTransport::Stdio),
        command: Some(COMMAND.to_string()),
        args: Some(vec!["-y".to_string()]),
        env: Some(BTreeMap::from([(
            TOKEN_KEY.to_string(),
            secret.to_string(),
        )])),
        ..Default::default()
    }
}

fn file_text(root: &Path) -> String {
    std::fs::read_to_string(root.join(MCP_FILE)).unwrap()
}

#[test]
fn a_streamable_http_entry_is_http_and_can_be_switched_back_on() {
    let workspace = TempWorkspace::new("mcp_servers_streamable");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    let declared = json!({"mcpServers": {NAME:
        {"type": "streamable-http", "serverUrl": URL, "enabled": false}}});
    std::fs::write(root.join(MCP_FILE), declared.to_string()).unwrap();
    let listed = list_servers(root, McpServerSource::Project, &registry).unwrap();
    assert_eq!(listed[0].transport, McpTransport::Http);
    assert_eq!(listed[0].url.as_deref(), Some(URL));
    assert!(!listed[0].enabled);
    let toggle = McpServerUpsertRequest {
        enabled: Some(true),
        ..Default::default()
    };
    let summary = upsert_server(root, NAME, toggle, McpServerSource::Project).unwrap();
    assert!(summary.enabled);
    assert_eq!(summary.url.as_deref(), Some(URL));
    assert!(file_text(root).contains("streamable-http"));
    assert!(!file_text(root).contains("\"enabled\""));
}

#[test]
fn an_unknown_type_with_a_command_stays_stdio_in_the_listing_registry_and_toggle() {
    let workspace = TempWorkspace::new("mcp_servers_unknown_type");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    let declared = json!({"mcpServers": {NAME: {"type": UNKNOWN_TYPE, "command": COMMAND}}});
    std::fs::write(root.join(MCP_FILE), declared.to_string()).unwrap();
    let listed = list_servers(root, McpServerSource::Project, &registry).unwrap();
    assert_eq!(listed[0].transport, McpTransport::Stdio);
    sync_registry(&registry, WORKSPACE_REGISTRY_KEY, root).unwrap();
    let id = format!("{REGISTRY_ID_PREFIX}{WORKSPACE_REGISTRY_KEY}");
    assert_eq!(
        registry.resolve(Some(&id)).unwrap().unwrap().servers.len(),
        1
    );
    let toggle = McpServerUpsertRequest {
        enabled: Some(false),
        ..Default::default()
    };
    let summary = upsert_server(root, NAME, toggle, McpServerSource::Project).unwrap();
    assert_eq!(summary.transport, McpTransport::Stdio);
    assert!(!summary.enabled);
}

#[test]
fn an_unknown_type_switched_to_http_is_written_as_http() {
    let workspace = TempWorkspace::new("mcp_servers_unknown_to_http");
    let root = workspace.path();
    let declared = json!({"mcpServers": {NAME: {"type": UNKNOWN_TYPE, "command": COMMAND}}});
    std::fs::write(root.join(MCP_FILE), declared.to_string()).unwrap();
    let switch = McpServerUpsertRequest {
        transport: Some(McpTransport::Http),
        url: Some(URL.to_string()),
        ..Default::default()
    };
    upsert_server(root, NAME, switch, McpServerSource::Project).unwrap();
    let document: Value = serde_json::from_str(&file_text(root)).unwrap();
    assert_eq!(document[SERVERS_KEY][NAME][TYPE_KEY], TYPE_HTTP);
}

#[test]
fn mcp_upsert_writes_the_file_and_the_listing_hides_secret_values() {
    let workspace = TempWorkspace::new("mcp_servers_list");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    upsert_server(root, NAME, stdio_request(SECRET), McpServerSource::Project).unwrap();
    assert!(file_text(root).contains(SECRET));
    let listing = list_servers(root, McpServerSource::Project, &registry).unwrap();
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].env_keys, vec![TOKEN_KEY.to_string()]);
    assert!(!serde_json::to_string(&listing).unwrap().contains(SECRET));
}

#[test]
fn mcp_update_keeps_a_secret_left_empty_and_the_toggle_keeps_everything() {
    let workspace = TempWorkspace::new("mcp_servers_keep");
    let root = workspace.path();
    upsert_server(root, NAME, stdio_request(SECRET), McpServerSource::Project).unwrap();
    upsert_server(root, NAME, stdio_request(""), McpServerSource::Project).unwrap();
    assert!(file_text(root).contains(SECRET));
    let toggle = McpServerUpsertRequest {
        enabled: Some(false),
        ..Default::default()
    };
    let disabled = upsert_server(root, NAME, toggle, McpServerSource::Project).unwrap();
    assert!(!disabled.enabled);
    assert!(file_text(root).contains(SECRET));
    let toggle = McpServerUpsertRequest {
        enabled: Some(true),
        ..Default::default()
    };
    assert!(
        upsert_server(root, NAME, toggle, McpServerSource::Project)
            .unwrap()
            .enabled
    );
}

#[test]
fn mcp_validation_refuses_bad_names_and_incomplete_transports() {
    let workspace = TempWorkspace::new("mcp_servers_invalid");
    let root = workspace.path();
    let refused = |name: &str, request: McpServerUpsertRequest| {
        upsert_server(root, name, request, McpServerSource::Project)
            .unwrap_err()
            .downcast::<McpServerInvalid>()
            .unwrap()
            .0
    };
    assert_eq!(refused("bad name", stdio_request("")), INVALID_NAME);
    let no_command = McpServerUpsertRequest {
        transport: Some(McpTransport::Stdio),
        ..Default::default()
    };
    assert_eq!(refused(NAME, no_command), STDIO_NEEDS_COMMAND);
    let bad_url = McpServerUpsertRequest {
        transport: Some(McpTransport::Http),
        url: Some("ftp://example.com".to_string()),
        ..Default::default()
    };
    assert_eq!(refused(NAME, bad_url), HTTP_NEEDS_URL);
    assert_eq!(
        refused(NAME, McpServerUpsertRequest::default()),
        MISSING_TRANSPORT
    );
    assert!(!root.join(MCP_FILE).exists());
}

#[test]
fn mcp_delete_removes_the_server_and_the_registry_follows() {
    let workspace = TempWorkspace::new("mcp_servers_delete");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    let http = McpServerUpsertRequest {
        transport: Some(McpTransport::Http),
        url: Some(URL.to_string()),
        headers: Some(BTreeMap::from([(
            "Authorization".to_string(),
            SECRET.to_string(),
        )])),
        ..Default::default()
    };
    upsert_server(root, NAME, http, McpServerSource::Project).unwrap();
    sync_registry(&registry, WORKSPACE_REGISTRY_KEY, root).unwrap();
    let id = format!("{REGISTRY_ID_PREFIX}{WORKSPACE_REGISTRY_KEY}");
    assert_eq!(
        registry.resolve(Some(&id)).unwrap().unwrap().servers.len(),
        1
    );
    assert!(delete_server(root, NAME).unwrap());
    assert!(!delete_server(root, NAME).unwrap());
    sync_registry(&registry, WORKSPACE_REGISTRY_KEY, root).unwrap();
    assert!(registry
        .resolve(Some(&id))
        .unwrap()
        .unwrap()
        .servers
        .is_empty());
}

#[test]
fn mcp_registry_follows_a_file_naming_variables_and_leaves_out_an_unset_one() {
    const SET: &str = "AIDP_TEST_MCP_TOKEN";
    let workspace = TempWorkspace::new("mcp_servers_variables");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    std::env::set_var(SET, SECRET);
    std::fs::write(
        root.join(MCP_FILE),
        r#"{"mcpServers":{
            "set":{"url":"https://example.com/mcp","headers":{"A":"Bearer ${AIDP_TEST_MCP_TOKEN}"}},
            "defaulted":{"command":"npx","args":["${AIDP_TEST_MCP_UNSET:-.}"]},
            "unset":{"command":"${AIDP_TEST_MCP_UNSET}"}}}"#,
    )
    .unwrap();

    sync_registry(&registry, WORKSPACE_REGISTRY_KEY, root).unwrap();

    let id = format!("{REGISTRY_ID_PREFIX}{WORKSPACE_REGISTRY_KEY}");
    let configuration = registry.resolve(Some(&id)).unwrap().unwrap();
    let names: Vec<&str> = configuration
        .servers
        .iter()
        .map(|server| server.name.as_str())
        .collect();
    assert_eq!(names, ["defaulted", "set"]);
    assert_eq!(
        configuration
            .expand(&configuration.servers[1].headers["A"])
            .unwrap(),
        format!("Bearer {SECRET}")
    );
    assert_eq!(
        configuration
            .expand(&configuration.servers[0].args[0])
            .unwrap(),
        "."
    );
}

#[test]
fn mcp_update_of_an_sse_server_keeps_its_type() {
    let workspace = TempWorkspace::new("mcp_servers_sse");
    let root = workspace.path();
    std::fs::write(
        root.join(MCP_FILE),
        r#"{"mcpServers":{"github":{"type":"sse","url":"https://example.com/sse"}}}"#,
    )
    .unwrap();
    let toggle = McpServerUpsertRequest {
        enabled: Some(false),
        ..Default::default()
    };
    upsert_server(root, NAME, toggle, McpServerSource::Project).unwrap();
    let document: Value = serde_json::from_str(&file_text(root)).unwrap();
    assert_eq!(document[SERVERS_KEY][NAME][TYPE_KEY], TYPE_SSE);
}

#[test]
fn mcp_servers_that_are_not_an_object_are_refused_and_left_on_disk() {
    let workspace = TempWorkspace::new("mcp_servers_not_object");
    let root = workspace.path();
    let text = r#"{"mcpServers":["github"]}"#;
    std::fs::write(root.join(MCP_FILE), text).unwrap();
    let registry = McpConfigurationRegistry::default();
    for error in [
        upsert_server(root, NAME, stdio_request(SECRET), McpServerSource::Project).unwrap_err(),
        delete_server(root, NAME).unwrap_err(),
        list_servers(root, McpServerSource::Project, &registry).unwrap_err(),
        sync_registry(&registry, WORKSPACE_REGISTRY_KEY, root).unwrap_err(),
    ] {
        assert_eq!(
            error.downcast::<McpServerInvalid>().unwrap().0,
            SERVERS_NOT_OBJECT
        );
    }
    assert_eq!(file_text(root), text);
}

#[test]
fn mcp_server_names_are_never_dot_entries() {
    assert!(!valid_name("."));
    assert!(!valid_name(".."));
    assert!(valid_name(".hidden-server_1"));
}

#[test]
fn each_server_source_keeps_its_published_word() {
    let sources = [
        McpServerSource::Project,
        McpServerSource::Workspace,
        McpServerSource::Runtime,
    ];
    assert_eq!(
        serde_json::to_string(&sources).unwrap(),
        r#"["project","workspace","runtime"]"#
    );
}
