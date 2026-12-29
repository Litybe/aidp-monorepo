use super::*;
use aidp_testkit::TempWorkspace;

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
        Some(BTreeSet::from([DEFAULT_ACTIVE_SERVER.to_string()]))
    );
    store.enable(SESSION, ART).expect("enable");

    assert_eq!(
        store.session(SESSION).enabled,
        Some(BTreeSet::from([
            DEFAULT_ACTIVE_SERVER.to_string(),
            ART.to_string()
        ]))
    );
    assert_eq!(store.defaults().len(), 1);
}

#[test]
fn a_resumed_session_keeps_the_interdictions_of_its_parent() {
    let workspace = TempWorkspace::new("mcp-hub-denied");
    let store = McpHubStore::new(workspace.path());
    let denied = BTreeMap::from([(UNITY.to_string(), vec![ALL_TOOLS.to_string()])]);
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
