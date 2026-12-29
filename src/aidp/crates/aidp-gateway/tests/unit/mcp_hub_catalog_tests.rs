use super::*;
use aidp_agents::{McpServerConfig, McpTransport};

const SESSION: &str = "session";
const UNITY: &str = "unity-mcp";
const ART: &str = "aseprite";

fn known() -> BTreeMap<String, McpHubDefinition> {
    [UNITY, ART]
        .into_iter()
        .map(|name| {
            let config = McpServerConfig {
                name: name.to_string(),
                transport: McpTransport::Stdio,
                url: None,
                headers: BTreeMap::new(),
                command: None,
                args: Vec::new(),
                env: BTreeMap::new(),
            };
            let definition = McpHubDefinition {
                config,
                problem: None,
            };
            (name.to_string(), definition)
        })
        .collect()
}

#[test]
fn a_forbidden_server_is_shown_as_such_and_cannot_be_enabled() {
    let workspace = tempfile::tempdir().expect("temp dir");
    let store = McpHubStore::new(workspace.path());
    let denied = BTreeMap::from([(UNITY.to_string(), vec!["*".to_string()])]);
    store
        .open(SESSION, None, &denied, &Default::default())
        .expect("open");

    let refused = enable(&store, SESSION, &known(), UNITY).expect_err("denied");
    let shown = enable(&store, SESSION, &known(), ART).expect("enable");

    assert_eq!(refused.to_string(), format!("{DENIED_SERVER}: {UNITY}"));
    assert!(shown
        .servers
        .iter()
        .any(|server| server.name == ART && server.active));
    assert!(shown
        .servers
        .iter()
        .any(|server| server.name == UNITY && server.denied && !server.active));
}
