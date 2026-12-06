use super::*;

fn row(provider: &str, id: &str, at: i64) -> OwnedSessionRow {
    OwnedSessionRow {
        provider: provider.to_string(),
        session_id: id.to_string(),
        cwd: "/work".to_string(),
        title: "t".to_string(),
        started_at_ms: at,
    }
}

#[test]
fn list_returns_only_the_rows_of_one_provider_newest_first() {
    let database = StateDb::open_in_memory().unwrap();
    record(&database, &row("free", "a", 1)).unwrap();
    record(&database, &row("free", "b", 2)).unwrap();
    record(&database, &row("claude", "c", 3)).unwrap();
    let ids: Vec<_> = list(&database, "free")
        .unwrap()
        .into_iter()
        .map(|r| r.session_id)
        .collect();
    assert_eq!(ids, ["b", "a"]);
}

#[test]
fn recording_twice_keeps_the_first_row() {
    let database = StateDb::open_in_memory().unwrap();
    record(&database, &row("free", "a", 1)).unwrap();
    record(&database, &row("free", "a", 9)).unwrap();
    let rows = list(&database, "free").unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].started_at_ms, 1);
}
