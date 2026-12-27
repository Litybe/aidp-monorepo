use super::*;
use crate::indexer::Indexer;
use crate::models::constants::code_graph::{DEFAULT_DEPTH, DEFAULT_LIMIT};
use crate::models::index_options::IndexOptions;
use crate::test_support::*;

const SCIP_FILE: &str = "index.scip";

fn scip_store(root: &Path) -> MemoryStore {
    let store = MemoryStore::open_in_memory().unwrap();
    let path = root.join(SCIP_FILE);
    std::fs::write(&path, scip_index()).unwrap();
    let report = import_scip(&store, PROJECT, &path).unwrap();
    assert_eq!((report.nodes, report.edges, report.files), (7, 4, 2));
    store
}

fn question(action: GraphAction, symbol: &str) -> GraphQuery {
    GraphQuery {
        project: PROJECT.to_string(),
        action,
        symbol: symbol.to_string(),
        target: None,
        depth: DEFAULT_DEPTH,
        limit: DEFAULT_LIMIT,
    }
}

fn names(result: &GraphResult) -> Vec<&str> {
    result.nodes.iter().map(|node| node.name.as_str()).collect()
}

#[test]
fn symbol_callers_callees_and_impact_follow_the_edges() {
    let dir = tempfile::tempdir().unwrap();
    let store = scip_store(dir.path());
    let symbol = query(&store, &question(GraphAction::Symbol, "jump")).unwrap();
    assert_eq!(names(&symbol), ["Jump", "Update", "ApplyDamage"]);
    let callers = query(&store, &question(GraphAction::Callers, "ApplyDamage")).unwrap();
    assert_eq!(names(&callers), ["ApplyDamage", "Jump", "Update"]);
    let mut shallow = question(GraphAction::Callers, "ApplyDamage");
    shallow.depth = 1;
    assert_eq!(
        names(&query(&store, &shallow).unwrap()),
        ["ApplyDamage", "Jump"]
    );
    let callees = query(&store, &question(GraphAction::Callees, "Update")).unwrap();
    assert_eq!(names(&callees), ["Update", "Jump", "ApplyDamage"]);
    let impact = query(&store, &question(GraphAction::Impact, "Actor")).unwrap();
    assert_eq!(names(&impact), ["Actor", "Player"]);
}

#[test]
fn path_skeleton_and_limit() {
    let dir = tempfile::tempdir().unwrap();
    let store = scip_store(dir.path());
    let mut path = question(GraphAction::Path, "Update");
    path.target = Some("ApplyDamage".to_string());
    let result = query(&store, &path).unwrap();
    assert_eq!(result.paths, [[SCIP_UPDATE, SCIP_JUMP, SCIP_APPLY]]);
    let skeleton = format_skeleton(&result);
    assert!(skeleton.contains("method Jump — Assets/Scripts/Player.cs:9-13 | public void Jump()"));
    assert!(skeleton.contains("path: Update -> Jump -> ApplyDamage"));
    let mut limited = question(GraphAction::Callees, "Update");
    limited.limit = 1;
    let result = query(&store, &limited).unwrap();
    assert!(result.truncated);
    assert_eq!(names(&result), ["Update"]);
    let unknown = query(&store, &question(GraphAction::Symbol, "Nope"));
    assert!(matches!(unknown, Err(MemoryError::NotFound(_))));
}

#[test]
fn indexing_falls_back_to_graphify_until_a_scip_index_appears() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    let index = || {
        Indexer::new(&store)
            .index(&project, &IndexOptions::default())
            .unwrap()
    };
    index();
    let callers = question(GraphAction::Callers, "ApplyDamage");
    assert_eq!(
        names(&query(&store, &callers).unwrap()),
        ["ApplyDamage", "Jump"]
    );
    std::fs::write(dir.path().join(SCIP_FILE), scip_index()).unwrap();
    index();
    index();
    assert_eq!(
        names(&query(&store, &callers).unwrap()),
        ["ApplyDamage", "Jump", "Update"]
    );
    std::fs::remove_file(dir.path().join(SCIP_FILE)).unwrap();
    index();
    assert!(has_scip_graph(&store, PROJECT).unwrap());
}

#[test]
fn a_broken_file_keeps_the_stored_graph_and_purge_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = scip_store(dir.path());
    let broken = dir.path().join("broken.scip");
    std::fs::write(&broken, [0xff]).unwrap();
    assert!(import_scip(&store, PROJECT, &broken).is_err());
    assert!(has_scip_graph(&store, PROJECT).unwrap());
    store.purge_index(PROJECT).unwrap();
    let gone = query(&store, &question(GraphAction::Symbol, "Jump"));
    assert!(matches!(gone, Err(MemoryError::NotFound(_))));
}
