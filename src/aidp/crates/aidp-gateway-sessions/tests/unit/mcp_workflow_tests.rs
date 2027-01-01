use super::*;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as SERVER_NAME;
use aidp_agents::models::constants::mcp::RAG_SERVER_NAME;
use aidp_testkit::temp_workspace::TempWorkspace;

const ART_FLOW: &str = "game-art-goal";
const AUDIO_PIPELINE: &str = "audio-produce-goal";
const CODE_FLOW: &str = "game-bug-code-goal";
const SESSION: &str = "session";
const DECLARED: &str = "blender";
const CHOSEN: &str = "chosen";
const PARENT: &str = "parent-goal";

#[test]
fn the_rules_follow_the_kind_of_work_and_the_checkout() {
    assert_eq!(rules(ART_FLOW, false), owned(ART_SERVERS));
    assert_eq!(rules(AUDIO_PIPELINE, false), owned(AUDIO_SERVERS));
    assert_eq!(rules(CODE_FLOW, true), owned([UNITY_SERVER]));
    assert!(rules(CODE_FLOW, false).is_empty());
}

#[test]
fn the_user_list_replaces_the_rules_and_the_declared_servers() {
    let workspace = TempWorkspace::new("mcp-workflow");
    let store = McpHubStore::new(workspace.path());
    let declared = [DECLARED.to_string()];
    assert!(flow_servers(&store, ART_FLOW, false, &declared)
        .servers
        .contains(DECLARED));

    store
        .set_workflow_override(McpWorkflowKind::Flow, ART_FLOW, Some(owned([CHOSEN])))
        .expect("override");
    let flow = flow_servers(&store, ART_FLOW, false, &declared);
    let servers = session_servers(
        &store,
        None,
        workspace.path(),
        Some(AUDIO_PIPELINE),
        Some(&flow),
    );

    assert_eq!(servers, owned([CHOSEN]));
    store
        .set_workflow_override(McpWorkflowKind::Flow, ART_FLOW, None)
        .expect("reset");
    assert!(!flow_servers(&store, ART_FLOW, false, &declared).overridden);
}

#[test]
fn a_pipeline_declares_its_servers_and_the_ones_it_composes() {
    let workspace = TempWorkspace::new("mcp-workflow-compose");
    let templates = workspace.path().join(TEMPLATES_DIR);
    std::fs::create_dir_all(&templates).expect("templates");
    std::fs::write(
        templates.join("child-goal.yaml"),
        include_str!("../fixtures/mcp_workflow/child-goal.yaml"),
    )
    .expect("child");
    std::fs::write(
        templates.join("parent-goal.yaml"),
        include_str!("../fixtures/mcp_workflow/parent-goal.yaml"),
    )
    .expect("parent");

    assert_eq!(
        declared_by_pipeline(Some(workspace.path()), None, PARENT),
        owned([DECLARED, CHOSEN])
    );
}

#[test]
fn a_launch_adds_the_workflow_servers_to_the_defaults() {
    let workspace = TempWorkspace::new("mcp-workflow-open");
    let store = McpHubStore::new(workspace.path());

    store
        .open(SESSION, None, &Default::default(), &owned([DECLARED]))
        .expect("open");

    assert_eq!(
        store.session(SESSION).enabled,
        Some(owned([SERVER_NAME, RAG_SERVER_NAME, DECLARED]))
    );
}

#[test]
fn a_pipeline_that_exists_but_does_not_load_is_warned_about() {
    let workspace = TempWorkspace::new("mcp-workflow-broken");
    let templates = workspace.path().join(TEMPLATES_DIR);
    std::fs::create_dir_all(&templates).expect("templates");
    std::fs::write(templates.join("broken-goal.yaml"), "id: [").expect("broken");

    let logs = crate::captured_logs::logs_of(|| {
        assert!(declared_by_pipeline(Some(workspace.path()), None, "broken-goal").is_empty());
    });

    assert!(logs.contains("WARN"), "{logs}");
}
