use super::*;
use aidp_testkit::TempWorkspace;
use std::collections::BTreeMap;

const NAME: &str = "github";
const SECRET: &str = "ghp_private_value";
const TOKEN_KEY: &str = "TOKEN";
const COMMAND: &str = "npx";
const URL: &str = "https://example.com/mcp";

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
fn mcp_upsert_writes_the_file_and_the_listing_hides_secret_values() {
    let workspace = TempWorkspace::new("mcp_servers_list");
    let root = workspace.path();
    let registry = McpConfigurationRegistry::default();
    upsert_server(root, NAME, stdio_request(SECRET), SOURCE_PROJECT).unwrap();
    assert!(file_text(root).contains(SECRET));
    let listing = list_servers(root, SOURCE_PROJECT, &registry).unwrap();
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].env_keys, vec![TOKEN_KEY.to_string()]);
    assert!(!serde_json::to_string(&listing).unwrap().contains(SECRET));
}

#[test]
fn mcp_update_keeps_a_secret_left_empty_and_the_toggle_keeps_everything() {
    let workspace = TempWorkspace::new("mcp_servers_keep");
    let root = workspace.path();
    upsert_server(root, NAME, stdio_request(SECRET), SOURCE_PROJECT).unwrap();
    upsert_server(root, NAME, stdio_request(""), SOURCE_PROJECT).unwrap();
    assert!(file_text(root).contains(SECRET));
    let toggle = McpServerUpsertRequest {
        enabled: Some(false),
        ..Default::default()
    };
    let disabled = upsert_server(root, NAME, toggle, SOURCE_PROJECT).unwrap();
    assert!(!disabled.enabled);
    assert!(file_text(root).contains(SECRET));
    let toggle = McpServerUpsertRequest {
        enabled: Some(true),
        ..Default::default()
    };
    assert!(
        upsert_server(root, NAME, toggle, SOURCE_PROJECT)
            .unwrap()
            .enabled
    );
}

#[test]
fn mcp_validation_refuses_bad_names_and_incomplete_transports() {
    let workspace = TempWorkspace::new("mcp_servers_invalid");
    let root = workspace.path();
    let refused = |name: &str, request: McpServerUpsertRequest| {
        upsert_server(root, name, request, SOURCE_PROJECT)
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
    upsert_server(root, NAME, http, SOURCE_PROJECT).unwrap();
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
