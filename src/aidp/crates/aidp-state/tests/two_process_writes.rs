//! The CLI and the daemon are two processes writing one database file: the test re-executes
//! this very test binary as the second writer.

use aidp_state::StateDb;
use std::path::Path;
use std::process::Command;

const CHILD_DB_ENV: &str = "AIDP_STATE_TEST_CHILD_DB";
const TEST_NAME: &str = "two_process_writes::parent_and_child_write_the_same_file";
const CREATE: &str = "CREATE TABLE IF NOT EXISTS rows (writer TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY (writer, n))";
const INSERT: &str = "INSERT INTO rows (writer, n) VALUES (?1, ?2)";
const COUNT_BY_WRITER: &str = "SELECT COUNT(*) FROM rows WHERE writer = ?1";
const PARENT: &str = "parent";
const CHILD: &str = "child";
const ROWS: i64 = 300;
const EXACT_FLAG: &str = "--exact";
const NOCAPTURE_FLAG: &str = "--nocapture";

fn write_rows(path: &Path, writer: &str) {
    let db = StateDb::open(path).unwrap();
    db.write(|tx| Ok(tx.execute_batch(CREATE)?)).unwrap();
    for n in 0..ROWS {
        db.write(|tx| Ok(tx.execute(INSERT, rusqlite::params![writer, n])?))
            .unwrap();
    }
}

#[test]
fn parent_and_child_write_the_same_file() {
    if let Ok(child_path) = std::env::var(CHILD_DB_ENV) {
        write_rows(Path::new(&child_path), CHILD);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    drop(StateDb::open(&path).unwrap());
    let mut child_command = Command::new(std::env::current_exe().unwrap());
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("AIDP_") {
            child_command.env_remove(name);
        }
    }
    let mut child = child_command
        .args([TEST_NAME, EXACT_FLAG, NOCAPTURE_FLAG])
        .env(CHILD_DB_ENV, &path)
        .spawn()
        .unwrap();
    write_rows(&path, PARENT);
    assert!(child.wait().unwrap().success());
    let db = StateDb::open(&path).unwrap();
    for writer in [PARENT, CHILD] {
        let rows: i64 = db
            .read(|c| Ok(c.query_row(COUNT_BY_WRITER, [writer], |r| r.get(0))?))
            .unwrap();
        assert_eq!(rows, ROWS, "{writer}");
    }
}
