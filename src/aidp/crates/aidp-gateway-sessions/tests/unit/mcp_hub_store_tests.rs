use super::*;
use aidp_agents::models::constants::launch_policy::DENY_ALL_TOOLS;
use aidp_testkit::temp_workspace::TempWorkspace;

const SESSION: &str = "first";
const RESUMED: &str = "second";
const UNITY: &str = "unity-mcp";
const ART: &str = "aseprite";

#[test]
fn a_session_follows_the_defaults_until_it_enables_a_server() {
    let workspace = TempWorkspace::new("mcp-hub-store");
    let store = McpHubStore::new(workspace.path());

    assert_eq!(
        store.session(SESSION).enabled,
        Some(BTreeSet::from([
            SERVER_NAME.to_string(),
            RAG_SERVER_NAME.to_string()
        ]))
    );
    store.enable(SESSION, ART).expect("enable");

    assert_eq!(
        store.session(SESSION).enabled,
        Some(BTreeSet::from([
            SERVER_NAME.to_string(),
            RAG_SERVER_NAME.to_string(),
            ART.to_string()
        ]))
    );
    assert_eq!(store.defaults().len(), 2);
}

#[test]
fn a_resumed_session_keeps_the_interdictions_of_its_parent() {
    let workspace = TempWorkspace::new("mcp-hub-denied");
    let store = McpHubStore::new(workspace.path());
    let denied = BTreeMap::from([(UNITY.to_string(), vec![DENY_ALL_TOOLS.to_string()])]);
    store
        .open(SESSION, None, &denied, &BTreeSet::new())
        .expect("open");

    store
        .open(RESUMED, Some(SESSION), &BTreeMap::new(), &BTreeSet::new())
        .expect("resume");

    let kept = store.session(RESUMED).denied_tools;
    assert!(server_denied(&kept, "unity_mcp"));
    assert!(!server_denied(&kept, ART));
}

#[test]
fn lists_saved_before_the_hub_had_a_switch_keep_it_and_later_ones_can_drop_it() {
    let workspace = TempWorkspace::new("mcp-hub-listed");
    let saved =
        r#"{"defaults":["aseprite"],"sessions":{"first":{"hub":true,"enabled":["aseprite"]}}}"#;
    std::fs::write(workspace.path().join(STORE_FILE), saved).expect("file");
    let store = McpHubStore::new(workspace.path());
    let hub = |servers: BTreeSet<String>| servers.contains(SERVER_NAME);

    assert!(hub(store.defaults()));
    assert!(hub(store.session(SESSION).enabled.expect("enabled")));
    store
        .set_enabled(SESSION, BTreeSet::from([ART.to_string()]))
        .expect("switch off");

    assert!(!hub(store.session(SESSION).enabled.expect("enabled")));
    assert!(hub(store.defaults()));
}
