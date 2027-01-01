use std::collections::BTreeMap;

use aidp_agents::models::model_price::ModelPrice;
use rusqlite::Connection;

use super::{archived_sessions, session_tree_cost, state_db_path, subagent_usages};

const SCHEMA: &str =
    "CREATE TABLE sessions (id TEXT PRIMARY KEY, parent_session_id TEXT, model TEXT, \
    billing_provider TEXT, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER, \
    cache_write_tokens INTEGER, reasoning_tokens INTEGER, estimated_cost_usd REAL)";
const ROWS: &str = "INSERT INTO sessions VALUES \
    ('root', NULL, 'gemini-helium-medium', 'antigravity-subscription-directsdk', 1000000, 100000, 2000000, 0, 0, 0.0), \
    ('child-claude', 'root', 'claude-sonnet-5-5', 'anthropic', 100, 50, 1000, 10, 5, 0.25), \
    ('grandchild-free', 'child-claude', 'auto:smart', 'freellm', 9000, 600, 70000, 0, 0, 0.0), \
    ('other', NULL, 'claude-sonnet-5-5', 'anthropic', 7, 7, 7, 7, 7, 9.0)";

fn prices() -> BTreeMap<String, ModelPrice> {
    let price = ModelPrice {
        input: 1.5,
        output: 7.5,
        cache_read: Some(0.075),
        cache_write: None,
    };
    BTreeMap::from([("gemini-helium".to_string(), price)])
}

#[test]
fn the_tree_cost_sums_priced_estimated_and_free_sessions() {
    let directory = tempfile::tempdir().expect("tempdir");
    let database = directory.path().join("state.db");
    let connection = Connection::open(&database).expect("open");
    connection.execute_batch(SCHEMA).expect("schema");
    connection.execute_batch(ROWS).expect("rows");
    drop(connection);
    let (usage, cost) = session_tree_cost(&database, "root", &prices())
        .expect("read")
        .expect("known session");
    assert_eq!(usage.input, 1_009_100);
    assert_eq!(usage.output, 100_650);
    assert_eq!(usage.cache_read, 2_071_000);
    assert_eq!(usage.cache_creation, 10);
    let helium = 1.5 + 0.75 + 0.15;
    assert!((cost - (helium + 0.25)).abs() < 1e-9, "{cost}");
}

#[test]
fn an_unknown_session_has_no_cost() {
    let directory = tempfile::tempdir().expect("tempdir");
    let database = directory.path().join("state.db");
    Connection::open(&database)
        .expect("open")
        .execute_batch(SCHEMA)
        .expect("schema");
    assert_eq!(
        session_tree_cost(&database, "root", &prices()).expect("read"),
        None
    );
}

#[test]
fn a_missing_database_is_an_error() {
    let directory = tempfile::tempdir().expect("tempdir");
    let database = directory.path().join("state.db");
    assert!(session_tree_cost(&database, "root", &prices()).is_err());
}

#[test]
fn the_database_follows_hermes_home_then_the_local_app_data() {
    let lookup = |home: Option<&'static str>| {
        move |name: &str| match name {
            "HERMES_HOME" => home.map(str::to_string),
            "LOCALAPPDATA" => Some("appdata".to_string()),
            _ => None,
        }
    };
    let explicit = state_db_path(lookup(Some("custom"))).expect("path");
    assert_eq!(explicit, std::path::Path::new("custom").join("state.db"));
    let default = state_db_path(lookup(None)).expect("path");
    assert_eq!(
        default,
        std::path::Path::new("appdata")
            .join("hermes")
            .join("state.db")
    );
}

#[test]
fn archived_sessions_tells_kept_archived_and_unknown_apart() {
    let directory = tempfile::tempdir().expect("tempdir");
    let database = directory.path().join("state.db");
    Connection::open(&database)
        .expect("open")
        .execute_batch(
            "CREATE TABLE sessions (id TEXT PRIMARY KEY, archived INTEGER NOT NULL); \
            INSERT INTO sessions VALUES ('kept', 0), ('archived', 1)",
        )
        .expect("rows");
    let ids = ["kept", "archived", "unknown"].map(str::to_string);
    let found = archived_sessions(&database, &ids).expect("read");
    assert_eq!(found.len(), 2);
    assert!(!found["kept"]);
    assert!(found["archived"]);
}

#[test]
fn subagent_usages_lists_direct_children_ordered_by_start() {
    let directory = tempfile::tempdir().expect("tempdir");
    let database = directory.path().join("state.db");
    Connection::open(&database)
        .expect("open")
        .execute_batch(
            "CREATE TABLE sessions (id TEXT PRIMARY KEY, parent_session_id TEXT, model TEXT, \
            billing_provider TEXT, started_at REAL, input_tokens INTEGER, output_tokens INTEGER, \
            cache_read_tokens INTEGER, cache_write_tokens INTEGER, estimated_cost_usd REAL); \
            INSERT INTO sessions VALUES \
            ('root', NULL, 'gemini-helium', 'antigravity', 100.0, 1, 2, 3, 4, 0.0), \
            ('c2', 'root', 'claude-sonnet-5-6', 'anthropic', 102.0, 10, 20, 30, 40, 0.5), \
            ('c1', 'root', 'gemini-helium-low', 'antigravity', 101.0, 1000000, 0, 0, 0, 0.0), \
            ('gc', 'c1', 'auto', 'freellm', 103.0, 9, 9, 9, 9, 0.0)",
        )
        .expect("rows");
    let found = subagent_usages(&database, "root", &prices()).expect("read");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "c1");
    assert_eq!(found[0].started_at_ms, Some(101_000));
    assert!((found[0].cost_usd - 1.5).abs() < 1e-9);
    assert_eq!(found[1].id, "c2");
    assert_eq!(found[1].model.as_deref(), Some("claude-sonnet-5-6"));
    assert!((found[1].cost_usd - 0.5).abs() < 1e-9);
}
