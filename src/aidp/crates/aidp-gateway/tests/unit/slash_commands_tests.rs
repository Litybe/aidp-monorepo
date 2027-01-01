use super::*;
use serde_json::json;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn find<'a>(
    items: &'a [SlashCommandItem],
    kind: SlashCommandKind,
    name: &str,
) -> &'a SlashCommandItem {
    items
        .iter()
        .find(|i| i.kind == kind && i.name == name)
        .unwrap()
}

#[test]
fn merges_events_and_disk_deduplicated_and_sorted() {
    let cwd = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    write(
        cwd.path(),
        ".claude/skills/alpha/SKILL.md",
        "---\nname: Alpha\ndescription: from disk\n---\nbody",
    );
    write(cwd.path(), ".claude/skills/beta/SKILL.md", "no frontmatter");
    write(cwd.path(), ".claude/skills/a/b/c/SKILL.md", "too deep");
    write(home.path(), ".claude/commands/deploy.md", "x");
    write(home.path(), ".claude/commands/team/review.md", "x");
    write(cwd.path(), ".mcp.json", r#"{"mcpServers":{"proj":{}}}"#);
    let project_key = cwd.path().to_string_lossy().replace('\\', "\\\\");
    let user_json = format!(
        r#"{{"mcpServers":{{"user":{{}}}},"projects":{{"{project_key}":{{"mcpServers":{{"scoped":{{}}}}}}}}}}"#
    );
    write(home.path(), ".claude.json", &user_json);
    write(
        home.path(),
        ".hermes/config.yaml",
        "mcp_servers:\n  hermes_one:\n    command: x\n",
    );
    write(
        local.path(),
        "hermes/config.yaml",
        "mcp_servers:\n  local_one: {}\n",
    );
    let events = vec![json!({
        "kind": "system",
        "slashCommands": ["compact", {"name": "deploy", "description": "ship it"}],
        "skills": ["Alpha"],
        "mcpServers": [{"name": "proj", "status": "connected"}, "plain"]
    })];
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: Some(home.path()),
        local_app_data: Some(local.path()),
        hermes_home: None,
        registered_servers: vec!["registered".to_string()],
    };
    let items = collect(&events, &sources);
    let alpha = find(&items, SlashCommandKind::Skill, "Alpha");
    assert_eq!(alpha.description.as_deref(), Some("from disk"));
    find(&items, SlashCommandKind::Skill, "beta");
    assert!(!items.iter().any(|i| i.name == "c"));
    let deploy = find(&items, SlashCommandKind::Command, "deploy");
    assert_eq!(deploy.description.as_deref(), Some("ship it"));
    find(&items, SlashCommandKind::Command, "team:review");
    let proj = find(&items, SlashCommandKind::Mcp, "proj");
    assert_eq!(proj.description.as_deref(), Some("connected"));
    for name in [
        "plain",
        "registered",
        "user",
        "scoped",
        "hermes_one",
        "local_one",
    ] {
        find(&items, SlashCommandKind::Mcp, name);
    }
    let keys: Vec<_> = items
        .iter()
        .map(|i| (i.name.to_lowercase(), i.kind))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    let unique: std::collections::BTreeSet<_> = items.iter().map(|i| (i.kind, &i.name)).collect();
    assert_eq!(unique.len(), items.len());
}

#[test]
fn a_user_config_larger_than_a_skill_file_still_lists_its_servers() {
    let cwd = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let filler = "x".repeat(MAX_FILE_BYTES as usize);
    let user_json = format!(r#"{{"history":"{filler}","mcpServers":{{"large":{{}}}}}}"#);
    write(home.path(), CLAUDE_HOME_JSON, &user_json);
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: Some(home.path()),
        local_app_data: None,
        hermes_home: None,
        registered_servers: Vec::new(),
    };
    find(&collect(&[], &sources), SlashCommandKind::Mcp, "large");
}

#[test]
fn missing_directories_yield_only_events() {
    let cwd = tempfile::tempdir().unwrap();
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: None,
        local_app_data: None,
        hermes_home: None,
        registered_servers: Vec::new(),
    };
    let events = vec![json!({"kind": "system", "skills": ["only"]})];
    let items = collect(&events, &sources);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, SlashCommandKind::Skill);
}

#[test]
fn collect_for_provider_gates_compact_to_supported_providers() {
    let cwd = tempfile::tempdir().unwrap();
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: None,
        local_app_data: None,
        hermes_home: None,
        registered_servers: Vec::new(),
    };
    let config = aidp_agents::ProvidersConfig::default();
    let claude = collect_for_provider(&[], &sources, &config, Some("claude"));
    assert!(claude
        .iter()
        .any(|i| i.kind == SlashCommandKind::Command && i.name == "compact"));
    let gemini = collect_for_provider(&[], &sources, &config, Some("gemini"));
    assert!(!gemini.iter().any(|i| i.name == "compact"));
    let antigravity = collect_for_provider(&[], &sources, &config, Some("antigravity"));
    assert!(!antigravity.iter().any(|i| i.name == "compact"));
}

#[test]
fn an_alias_of_the_claude_runner_has_compact() {
    let cwd = tempfile::tempdir().expect("cwd");
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: None,
        local_app_data: None,
        hermes_home: None,
        registered_servers: Vec::new(),
    };
    let config: aidp_agents::ProvidersConfig =
        serde_json::from_value(json!({"claude-free": {"runner": "claude"}})).expect("config");
    let items = collect_for_provider(&[], &sources, &config, Some("claude-free"));
    assert!(items
        .iter()
        .any(|i| i.kind == SlashCommandKind::Command && i.name == "compact"));
}

#[test]
fn hermes_home_replaces_the_default_hermes_folders() {
    let cwd = tempfile::tempdir().expect("cwd");
    let local = tempfile::tempdir().expect("local");
    let hermes = tempfile::tempdir().expect("hermes");
    std::fs::create_dir_all(local.path().join("hermes")).expect("dir");
    std::fs::write(
        local.path().join("hermes").join("config.yaml"),
        "mcp_servers:\n  stale: {}\n",
    )
    .expect("write");
    std::fs::write(
        hermes.path().join("config.yaml"),
        "mcp_servers:\n  current: {}\n",
    )
    .expect("write");
    let sources = SlashCommandSources {
        cwd: cwd.path(),
        home: None,
        local_app_data: Some(local.path()),
        hermes_home: Some(hermes.path()),
        registered_servers: Vec::new(),
    };
    let items = collect(&[], &sources);
    let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["current"]);
}
