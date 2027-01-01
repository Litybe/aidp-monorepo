use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use rusqlite::Connection;

fn fixture(rows: &[(&str, &str, &str, &str, &str)]) -> TempWorkspace {
    let home = TempWorkspace::new("agy-sessions");
    let file = database_path(home.path());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let connection = Connection::open(&file).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE conversation_summaries (conversation_id TEXT, project_id TEXT, title TEXT, preview TEXT, last_modified_time DATETIME, workspace_uris TEXT, status TEXT, step_count INTEGER, last_user_input_time DATETIME)",
        )
        .unwrap();
    for (id, title, preview, modified, uris) in rows {
        connection
            .execute(
                "INSERT INTO conversation_summaries (conversation_id, title, preview, last_modified_time, workspace_uris) VALUES (?1, ?2, ?3, ?4, ?5)",
                [id, title, preview, modified, uris],
            )
            .unwrap();
    }
    home
}

#[test]
fn lists_every_conversation_newest_first_with_title_else_preview() {
    let home = fixture(&[
        ("old", "Old title", "p", "2026-01-01 10:00:00", "/work/a"),
        (
            "new",
            "",
            "the preview",
            "2026-02-01 10:00:00",
            "file:///work/b",
        ),
    ]);
    let all = list_all(home.path());
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].id, "new");
    assert_eq!(all[0].first_prompt, "the preview");
    assert_eq!(all[0].cwd, "/work/b");
    assert_eq!(all[1].first_prompt, "Old title");
    assert_eq!(all[1].modified, "2026-01-01T10:00:00.000Z");
}

#[test]
fn modified_is_rfc3339_utc_whatever_the_stored_form() {
    let expected = "2026-01-01T10:00:00.000Z";
    assert_eq!(rfc3339_utc("2026-01-01 10:00:00"), expected);
    assert_eq!(rfc3339_utc("2026-01-01T10:00:00Z"), expected);
    assert_eq!(rfc3339_utc("2026-01-01T12:00:00+02:00"), expected);
    assert_eq!(rfc3339_utc("1767261600"), expected);
    assert_eq!(rfc3339_utc("1767261600000"), expected);
    assert_eq!(rfc3339_utc("not a date"), "not a date");
}

#[test]
fn per_project_listing_compares_normalised_paths() {
    let home = fixture(&[
        ("a", "A", "", "2026-01-01", "/work/a"),
        ("b", "B", "", "2026-01-02", "/work/b"),
    ]);
    let found = list(home.path(), "/work/a/");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, "a");
}

#[test]
fn workspace_uris_accept_a_path_a_uri_and_lists() {
    assert_eq!(first_workspace("/x/y"), "/x/y");
    assert_eq!(first_workspace("file:///x/y%20z"), "/x/y z");
    assert_eq!(first_workspace("file:///c%3A/Work/app"), "c:/Work/app");
    assert_eq!(first_workspace("file:///C:/Work/app"), "C:/Work/app");
    assert_eq!(first_workspace(r#"["file:///x/a","file:///x/b"]"#), "/x/a");
    assert_eq!(first_workspace("/x/a\n/x/b"), "/x/a");
    assert_eq!(first_workspace("C:\\Work\\a,b"), "C:\\Work\\a,b");
    assert_eq!(first_workspace(""), "");
}

#[test]
fn a_missing_or_broken_database_gives_an_empty_list() {
    let home = TempWorkspace::new("agy-sessions-missing");
    assert!(list_all(home.path()).is_empty());
    let file = database_path(home.path());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "not sqlite").unwrap();
    assert!(list_all(home.path()).is_empty());
}
