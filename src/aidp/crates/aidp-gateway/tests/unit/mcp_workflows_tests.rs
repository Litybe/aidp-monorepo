use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const LANE_FLOW: &str = "game-art-goal";
const PIPELINE: &str = "art-produce-goal";
const DECLARED: &str = "blender";

fn skill(workspace: &TempWorkspace) -> std::path::PathBuf {
    let templates = workspace.path().join("templates");
    std::fs::create_dir_all(templates.join("flows")).expect("templates");
    std::fs::write(
        templates.join("flows/game-art-goal.yaml"),
        include_str!("../fixtures/mcp_workflows/game-art-goal.yaml"),
    )
    .expect("flow");
    std::fs::write(
        templates.join("art-produce-goal.yaml"),
        include_str!("../fixtures/mcp_workflows/art-produce-goal.yaml"),
    )
    .expect("pipeline");
    workspace.path().to_path_buf()
}

#[test]
fn a_lane_flow_lists_its_pipeline_servers_and_never_unity() {
    let workspace = TempWorkspace::new("mcp-workflows");
    let root = skill(&workspace);
    let store = McpHubStore::new(workspace.path());

    let rows = list(&store, &root).expect("list").workflows;

    assert_eq!(rows[0].id, LANE_FLOW);
    assert!(rows[0].effective.contains(DECLARED));
    assert!(!rows[0].effective.contains(UNITY_SERVER));
    assert!(rows[0].denied.contains(UNITY_SERVER));
    assert_eq!(rows[1].id, PIPELINE);
}

#[test]
fn a_user_list_replaces_the_workflow_one_and_unknown_names_are_refused() {
    let workspace = TempWorkspace::new("mcp-workflows-set");
    let root = skill(&workspace);
    let store = McpHubStore::new(workspace.path());
    let none = BTreeMap::new();

    let row = set_override(
        &store,
        &root,
        &none,
        McpWorkflowKind::Flow,
        LANE_FLOW,
        Some(BTreeSet::new()),
    )
    .expect("override");
    assert!(row.effective.is_empty());

    for (id, enabled) in [
        (LANE_FLOW, Some(BTreeSet::from([DECLARED.to_string()]))),
        (DECLARED, None),
    ] {
        let error = set_override(&store, &root, &none, McpWorkflowKind::Flow, id, enabled)
            .expect_err("unknown");
        assert!(matches!(
            error.downcast_ref::<DomainError>(),
            Some(DomainError::NotFound(_))
        ));
    }
}
