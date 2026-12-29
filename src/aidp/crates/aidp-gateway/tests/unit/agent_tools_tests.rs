use super::*;
use serde_json::json;

const SECRET: &str = "s3cr3tValue0123456789abcdef";

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn server<'a>(tools: &'a AgentTools, name: &str) -> &'a AgentMcpServer {
    tools.mcp_servers.iter().find(|s| s.name == name).unwrap()
}

fn status(server: &AgentMcpServer, agent: AgentKind) -> &AgentMcpStatus {
    server.agents.iter().find(|s| s.agent == agent).unwrap()
}

fn collect_in(cwd: &Path, home: &Path, local: &Path) -> AgentTools {
    collect(&AgentToolsSources {
        cwd,
        boundary: Some(cwd),
        home: Some(home),
        local_app_data: Some(local),
        registered_servers: vec![McpServerConfig {
            name: "registered".to_string(),
            transport: McpTransport::Http,
            url: Some(format!("https://user:{SECRET}@host.test/mcp?key={SECRET}")),
            headers: BTreeMap::new(),
            command: None,
            args: Vec::new(),
            env: BTreeMap::new(),
        }],
        variable_defined: &|name| name == "DEFINED",
    })
}

#[test]
fn servers_are_merged_by_name_with_one_state_per_agent_and_no_secret() {
    let cwd = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    let shared =
        json!({"command": "run", "args": ["--token", SECRET, "${DEFINED}"], "env": {"A": SECRET}});
    write(
        home.path(),
        ".claude.json",
        &json!({"mcpServers": {"shared": shared}}).to_string(),
    );
    write(
        cwd.path(),
        ".mcp.json",
        &json!({"mcpServers": {"pending": {"command": "a"}, "approved": {"command": "b"}}})
            .to_string(),
    );
    write(
        cwd.path(),
        ".claude/settings.local.json",
        r#"{"enabledMcpjsonServers":["approved"]}"#,
    );
    write(
        local.path(),
        "hermes/config.yaml",
        "mcp_servers:\n  shared:\n    command: run\n    env:\n      A: ${MISSING}\n  off:\n    command: x\n    enabled: false\n",
    );
    write(
        local.path(),
        "hermes/cache/mcp_schema_cache.json",
        r#"{"shared":{"tools":[{"name":"one"},{"name":"two"}]}}"#,
    );
    write(
        home.path(),
        ".gemini/config/mcp_config.json",
        &json!({"mcpServers": {"web": {"serverUrl": format!("https://host.test/sse/{SECRET}?t=1"), "headers": {"Authorization": SECRET}}}}).to_string(),
    );
    let tools = collect_in(cwd.path(), home.path(), local.path());
    let shared = server(&tools, "shared");
    assert_eq!(shared.target, "run");
    assert_eq!(
        status(shared, AgentKind::Claude).state,
        AgentMcpState::Active
    );
    let hermes = status(shared, AgentKind::Hermes);
    assert_eq!(hermes.state, AgentMcpState::ToFix);
    assert_eq!(
        hermes.reason.as_deref(),
        Some(format!("{MISSING_VARIABLE} MISSING").as_str())
    );
    assert_eq!(
        shared.tools.as_deref(),
        Some(&["one".to_string(), "two".to_string()][..])
    );
    assert_eq!(
        status(server(&tools, "pending"), AgentKind::Claude)
            .reason
            .as_deref(),
        Some(PENDING_APPROVAL)
    );
    assert_eq!(
        status(server(&tools, "approved"), AgentKind::Claude).state,
        AgentMcpState::Active
    );
    assert_eq!(server(&tools, "approved").tools, None);
    let web = server(&tools, "web");
    assert_eq!(web.transport, McpTransport::Http);
    assert_eq!(web.target, "https://host.test/…");
    assert_eq!(server(&tools, "registered").target, "https://host.test/mcp");
    assert!(server(&tools, "registered").agents.is_empty());
    assert!(!tools.mcp_servers.iter().any(|s| s.name == "off"));
    assert!(!serde_json::to_string(&tools).unwrap().contains(SECRET));
}

#[test]
fn a_target_shows_the_program_and_what_it_runs_only() {
    let shown = [
        (
            "node C:/tools/aseprite-mcp.mjs --token abc",
            "node aseprite-mcp.mjs",
        ),
        ("C:/Users/me/relay_win.exe --mcp", "relay_win.exe"),
        (
            "npx -y chrome-devtools-mcp@latest --key abc",
            "npx chrome-devtools-mcp@latest",
        ),
        (
            "npx -y @scope/server@1.2.3 C:/data",
            "npx @scope/server@1.2.3",
        ),
        ("npx --token abc server", "npx"),
        (
            "run --password abc -H X-Custom:abc --header=X:abc user:abc@host/mcp",
            "run",
        ),
        (
            "python server.py host/mcp?t=abc ${UNSET:-abc}",
            "python server.py",
        ),
        ("run https://host/abc.js postgres://u:abc@h/db", "run"),
        ("API_KEY=abc", "…"),
    ];
    for (line, expected) in shown {
        assert_eq!(shown_command(line.split(' ')), expected, "{line}");
    }
    assert_eq!(shown_command(["sh -c 'TOKEN=abc run'"].into_iter()), "…");
}

#[test]
fn a_url_shows_its_host_and_usual_endpoint_only() {
    let shown = [
        ("https://api.pixellab.ai/mcp", "https://api.pixellab.ai/mcp"),
        (
            "http://127.0.0.1:3001/api/mcp?key=abc",
            "http://127.0.0.1:3001/api/mcp",
        ),
        ("https://user:abc@host/sse#abc", "https://host/sse"),
        ("https://host/${VAR:-abc}/mcp", "https://host/…"),
        ("https://host/abc123/mcp", "https://host/…"),
        ("https://user:p?abc@host/mcp", "…"),
        ("https://user:abc/def@host/mcp", "…"),
        ("https://${HOST}/mcp", "…"),
        ("host.test/mcp?t=abc", "host.test/mcp"),
    ];
    for (url, expected) in shown {
        assert_eq!(shown_url(url), expected, "{url}");
    }
}

#[test]
fn skills_and_commands_name_the_agents_that_see_them() {
    let cwd = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    let manifest = "---\nname: shared\ndescription: both\n---\n";
    write(home.path(), ".claude/skills/shared/SKILL.md", manifest);
    write(home.path(), ".gemini/skills/shared/SKILL.md", manifest);
    write(
        local.path(),
        "hermes/skills/category/deep/SKILL.md",
        "no frontmatter",
    );
    write(
        local.path(),
        "hermes/skills/category/muted/SKILL.md",
        "no frontmatter",
    );
    write(
        local.path(),
        "hermes/skills/.archive/old/SKILL.md",
        "no frontmatter",
    );
    write(
        local.path(),
        "hermes/config.yaml",
        "skills:\n  external_dirs:\n    - ~/.claude/skills\n  disabled:\n    - muted\n",
    );
    write(
        cwd.path(),
        ".claude/commands/team/review.md",
        "---\ndescription: Review\n---\n",
    );
    let tools = collect_in(cwd.path(), home.path(), local.path());
    let skills: Vec<_> = tools
        .skills
        .iter()
        .map(|s| (s.name.as_str(), s.agents.as_slice()))
        .collect();
    assert_eq!(
        skills,
        vec![
            ("deep", &[AgentKind::Hermes][..]),
            (
                "shared",
                &[AgentKind::Claude, AgentKind::Hermes, AgentKind::Agy][..]
            ),
        ]
    );
    assert_eq!(tools.commands.len(), 1);
    assert_eq!(tools.commands[0].name, "team:review");
    assert_eq!(tools.commands[0].description.as_deref(), Some("Review"));
}

#[test]
fn unreadable_sources_are_left_out() {
    let cwd = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    write(cwd.path(), ".mcp.json", "not json");
    write(home.path(), "hermes/config.yaml", ": : :");
    let tools = collect_in(cwd.path(), home.path(), home.path());
    assert_eq!(tools.mcp_servers.len(), 1);
}
