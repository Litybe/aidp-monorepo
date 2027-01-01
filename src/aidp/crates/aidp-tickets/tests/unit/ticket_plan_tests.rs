use super::*;
use crate::models::constants::sql::{
    SELECT_ARCHIVABLE, SELECT_BUG_KEYS, SELECT_BY_PR, SELECT_EVENTS, SELECT_EVENTS_OF,
};
use aidp_testkit::temp_workspace::TempWorkspace;

const EXPLAIN: &str = "EXPLAIN QUERY PLAN ";

fn plan(store: &TicketStore, sql: &str, bound: usize) -> String {
    store
        .database()
        .read(|connection| {
            let mut statement = connection.prepare(&format!("{EXPLAIN}{sql}"))?;
            let values: Vec<rusqlite::types::Value> = (0..bound)
                .map(|_| rusqlite::types::Value::Integer(1))
                .collect();
            let rows = statement
                .query_map(rusqlite::params_from_iter(values), |row| {
                    row.get::<_, String>(3)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let joined = rows.join(" | ");
            println!("plan: {sql}\n  -> {joined}");
            Ok(joined)
        })
        .unwrap()
}

fn store(name: &str) -> (TempWorkspace, TicketStore) {
    let workspace = TempWorkspace::new(name);
    let store = TicketStore::open(workspace.path()).unwrap();
    (workspace, store)
}

#[test]
fn the_events_of_one_ticket_are_read_through_the_key_and_instant_index() {
    let (_workspace, store) = store("plan-events");
    let of_ticket = plan(&store, SELECT_EVENTS_OF, 2);
    assert!(of_ticket.contains("ticket_events_key_at"), "{of_ticket}");
    assert!(!of_ticket.contains("TEMP B-TREE"), "{of_ticket}");
    let all = plan(&store, SELECT_EVENTS, 1);
    assert!(all.contains("ticket_events_at_id"), "{all}");
    assert!(!all.contains("TEMP B-TREE"), "{all}");
}

#[test]
fn no_ticket_statement_needs_the_redundant_key_and_id_index() {
    let (_workspace, store) = store("plan-redundant");
    for (sql, bound) in [(SELECT_EVENTS_OF, 2), (SELECT_EVENTS, 1)] {
        assert!(!plan(&store, sql, bound).contains("ticket_events_key "));
    }
    let found: i64 = store
        .database()
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'ticket_events_key'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(found, 0);
}

#[test]
fn the_bug_keys_come_from_a_partial_covering_index() {
    let (_workspace, store) = store("plan-bugs");
    let plan = plan(&store, SELECT_BUG_KEYS, 0);
    assert!(
        plan.contains("USING COVERING INDEX tickets_live_bugs"),
        "{plan}"
    );
}

#[test]
fn the_pr_lookup_uses_the_partial_index_with_its_case_insensitive_service() {
    let (_workspace, store) = store("plan-pr");
    let plan = plan(&store, SELECT_BY_PR, 2);
    assert!(
        plan.contains("USING INDEX tickets_pr (pr_number=? AND service=?)"),
        "{plan}"
    );
}

#[test]
fn the_archive_sweep_reads_keys_through_the_status_index() {
    let (_workspace, store) = store("plan-sweep");
    let plan = plan(&store, SELECT_ARCHIVABLE, 1);
    assert!(plan.contains("tickets_status_archived"), "{plan}");
}
