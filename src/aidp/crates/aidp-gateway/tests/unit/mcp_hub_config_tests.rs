use super::*;

const HERMES_CONFIG: &str = "mcp_servers:\n  web:\n    url: https://example.test/mcp\n    headers:\n      Authorization: Bearer ${WEB_KEY}\n  off:\n    command: node\n    enabled: false\n  self:\n    command: aidp\n    args: [mcp, hub]\n  broken:\n    command: ${NOPE}\n";
const HERMES_ENV: &str = "WEB_KEY=\"k1\"\n";
const CLAUDE_CONFIG: &str = r#"{"mcpServers":{"web":{"command":"other"},"local":{"type":"stdio","command":"node","args":["${DIR:-srv}/a.js"]}}}"#;

#[test]
fn definitions_merge_hermes_first_and_expand_variables() {
    let workspace = tempfile::tempdir().expect("temp dir");
    let hermes = workspace.path().join(HERMES_DIR);
    std::fs::create_dir_all(&hermes).expect("hermes dir");
    std::fs::write(hermes.join(HERMES_CONFIG_FILE), HERMES_CONFIG).expect("config");
    std::fs::write(hermes.join(HERMES_ENV_FILE), HERMES_ENV).expect("env");
    std::fs::write(workspace.path().join(CLAUDE_JSON_FILE), CLAUDE_CONFIG).expect("claude");

    let found = load(
        Some(workspace.path()),
        Some(workspace.path()),
        None,
        &|_| None,
    );

    assert_eq!(found.keys().collect::<Vec<_>>(), ["broken", "local", "web"]);
    assert_eq!(found["web"].config.transport, McpTransport::Http);
    assert_eq!(found["web"].config.headers["Authorization"], "Bearer k1");
    assert_eq!(found["local"].config.args, ["srv/a.js"]);
    assert_eq!(
        found["broken"].problem.as_deref(),
        Some("undefined variable: NOPE")
    );
}
