use super::*;

fn environment(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn configuration_runs_the_aidp_binary_with_project_and_daemon_url() {
    let configuration = configuration(
        &environment(&[
            ("AIDP_BIN", "C:/bin/aidp.exe"),
            ("AIDP_GATEWAY_URL", "http://127.0.0.1:3001"),
            ("AIDP_UI_TOKEN", "secret"),
        ]),
        "project-id",
    )
    .unwrap();
    configuration.validate().unwrap();
    let server = &configuration.servers[0];
    assert_eq!(server.name, "rag");
    assert_eq!(server.command.as_deref(), Some("C:/bin/aidp.exe"));
    assert_eq!(
        server.args,
        [
            "mcp",
            "rag",
            "--project",
            "project-id",
            "--daemon-url",
            "http://127.0.0.1:3001"
        ]
    );
    assert_eq!(server.env["AIDP_UI_TOKEN"], "secret");
}

#[test]
fn configuration_is_absent_without_an_aidp_binary() {
    assert!(configuration(&environment(&[("AIDP_GATEWAY_URL", "http://x")]), "p").is_none());
}

#[test]
fn configuration_omits_what_the_environment_does_not_name() {
    let configuration = configuration(&environment(&[("AIDP_BIN", "aidp")]), "p").unwrap();
    assert_eq!(
        configuration.servers[0].args,
        ["mcp", "rag", "--project", "p"]
    );
    assert!(configuration.servers[0].env.is_empty());
}

fn settings(yaml: &str) -> Settings {
    serde_yaml::from_str(yaml).unwrap()
}

#[test]
fn a_run_with_knowledge_enabled_gets_the_rag_project_and_tool() {
    for yaml in [
        "knowledge: true",
        "knowledge: { enabled: true, route: code }",
    ] {
        let project = project_of(&settings(yaml), "project-id");
        assert_eq!(project.as_deref(), Some("project-id"));
        let tools = allowed_tools(&["Read".to_string()], project.as_deref());
        assert_eq!(tools, ["Read", "mcp__rag__rag_search"]);
    }
}

#[test]
fn a_run_without_knowledge_gets_neither() {
    for yaml in [
        "max_correction_iterations: 2",
        "knowledge: false",
        "knowledge: { enabled: false }",
    ] {
        assert!(project_of(&settings(yaml), "project-id").is_none());
    }
    assert_eq!(allowed_tools(&["Read".to_string()], None), ["Read"]);
}
