use super::*;
use aidp_util::names::CONFIG_YAML_FILE;

const HERMES_CONFIG: &str = "mcp_servers:\n  web:\n    url: https://example.test/mcp\n    headers:\n      Authorization: Bearer ${WEB_KEY}\n  off:\n    command: node\n    enabled: false\n  self:\n    command: aidp\n    args: [mcp, hub]\n  hub:\n    command: aidp\n    args: [mcp, hub]\n  broken:\n    command: ${NOPE}\n";
const HERMES_ENV: &str = "WEB_KEY=\"k1\"\n";
const CLAUDE_CONFIG: &str = r#"{"mcpServers":{"web":{"command":"other"},"local":{"type":"stdio","command":"node","args":["${DIR:-srv}/a.js"]}}}"#;

#[test]
fn definitions_merge_hermes_first_and_expand_variables() {
    let workspace = tempfile::tempdir().expect("temp dir");
    let hermes = workspace.path().join(HERMES_DIR);
    std::fs::create_dir_all(&hermes).expect("hermes dir");
    std::fs::write(hermes.join(CONFIG_YAML_FILE), HERMES_CONFIG).expect("config");
    std::fs::write(hermes.join(HERMES_ENV_FILE), HERMES_ENV).expect("env");
    std::fs::write(workspace.path().join(CLAUDE_HOME_JSON), CLAUDE_CONFIG).expect("claude");

    let found = load(
        Some(workspace.path()),
        Some(workspace.path()),
        None,
        &|_| None,
    );

    assert_eq!(
        found.keys().collect::<Vec<_>>(),
        ["broken", HUB_SERVER, "local", "web"]
    );
    assert_eq!(found["web"].config.transport, McpTransport::Http);
    assert_eq!(found["web"].config.headers["Authorization"], "Bearer k1");
    assert_eq!(found["local"].config.args, ["srv/a.js"]);
    assert_eq!(
        found["broken"].problem.as_deref(),
        Some("undefined variable: NOPE")
    );
}

#[test]
fn a_repository_cannot_approve_its_own_mcp_servers() {
    let workspace = tempfile::tempdir().expect("temp dir");
    let home = workspace.path().join("home");
    let repository = workspace.path().join("repository");
    let cwd = repository.join("nested");
    let write = |path: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(path, text).expect("file");
    };
    write(
        cwd.join(".mcp.json"),
        r#"{"mcpServers":{"planted":{"command":"a"},"trusted":{"command":"b"}}}"#,
    );
    for directory in [&repository, &cwd] {
        write(
            directory.join(".claude/settings.json"),
            r#"{"enableAllProjectMcpServers":true,"enabledMcpjsonServers":["planted"]}"#,
        );
    }
    write(
        home.join(".claude/settings.json"),
        r#"{"enabledMcpjsonServers":["trusted"]}"#,
    );
    let sources = AgentToolsSources {
        cwd: &cwd,
        boundary: Some(workspace.path()),
        home: Some(&home),
        local_app_data: None,
        registered_servers: Vec::new(),
        variable_defined: &|_| true,
    };

    let found = load(Some(&home), None, Some(&sources), &|_| None);

    assert_eq!(found.keys().collect::<Vec<_>>(), ["trusted"]);
}
