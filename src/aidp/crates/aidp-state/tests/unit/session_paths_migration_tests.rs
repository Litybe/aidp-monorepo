use crate::db::StateDb;
use crate::models::constants::plain_path::META_SESSION_PATHS_DONE;

const SESSION_ID: &str = "session-a";
const OTHER_SESSION_ID: &str = "session-b";
const VERBATIM_CWD: &str = r"\\?\C:\work\game";
const PLAIN_CWD: &str = r"C:\work\game";
const VERBATIM_UNC: &str = r"\\?\UNC\srv\share\tree";
const PLAIN_UNC: &str = r"\\srv\share\tree";
const VERBATIM_KEY: &str = "//?/c:/work/game";
const PLAIN_KEY: &str = "c:/work/game";
const SELECT_ROW: &str = "SELECT workspace_key, data FROM sessions WHERE id = ?1";

fn insert(database: &StateDb, id: &str, key: &str, data: &serde_json::Value) {
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO sessions (id, project_id, project_name, status, started_at, origin_kind, workspace_key, data) VALUES (?1, 'p', 'p', 'done', 't', 'ui', ?2, ?3)",
                rusqlite::params![id, key, data.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
}

fn row(database: &StateDb, id: &str) -> (String, serde_json::Value) {
    let (key, data): (String, String) = database
        .read(|connection| {
            Ok(connection.query_row(SELECT_ROW, [id], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .unwrap();
    (key, serde_json::from_str(&data).unwrap())
}

#[test]
fn verbatim_session_paths_are_rewritten_plain_once_and_nothing_is_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("state.db");
    {
        let database = StateDb::open(&file).unwrap();
        insert(
            &database,
            SESSION_ID,
            VERBATIM_KEY,
            &serde_json::json!({"cwd": VERBATIM_CWD, "workspace": {"kind": "project", "path": VERBATIM_UNC}, "title": VERBATIM_CWD}),
        );
        database
            .write(|transaction| {
                transaction
                    .execute("DELETE FROM meta WHERE key = ?1", [META_SESSION_PATHS_DONE])?;
                Ok(())
            })
            .unwrap();
    }
    let database = StateDb::open(&file).unwrap();

    let (key, data) = row(&database, SESSION_ID);
    assert_eq!(data["cwd"], PLAIN_CWD);
    assert_eq!(data["workspace"]["path"], PLAIN_UNC);
    assert_eq!(data["title"], VERBATIM_CWD, "only the path fields change");
    assert_eq!(key, PLAIN_KEY);

    insert(
        &database,
        OTHER_SESSION_ID,
        VERBATIM_KEY,
        &serde_json::json!({"cwd": VERBATIM_CWD}),
    );
    drop(database);
    let database = StateDb::open(&file).unwrap();
    assert_eq!(row(&database, OTHER_SESSION_ID).1["cwd"], VERBATIM_CWD);
    let count: i64 = database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(count, 2);
}
