//! The CLI and the daemon write one database file: each writer has its own connection.

use aidp_state::db::StateDb;
use std::path::Path;
use std::sync::Barrier;

const CREATE: &str =
    "CREATE TABLE IF NOT EXISTS rows (writer TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY (writer, n))";
const INSERT: &str = "INSERT INTO rows (writer, n) VALUES (?1, ?2)";
const COUNT_BY_WRITER: &str = "SELECT COUNT(*) FROM rows WHERE writer = ?1";
const FIRST: &str = "first";
const SECOND: &str = "second";
const WRITERS: usize = 2;
const ROWS: i64 = 300;

fn write_rows(path: &Path, writer: &str, start: &Barrier) {
    let db = StateDb::open(path).unwrap();
    db.write(|tx| Ok(tx.execute_batch(CREATE)?)).unwrap();
    start.wait();
    for n in 0..ROWS {
        db.write(|tx| Ok(tx.execute(INSERT, rusqlite::params![writer, n])?))
            .unwrap();
    }
}

#[test]
fn two_connections_write_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.db");
    drop(StateDb::open(&path).unwrap());
    let start = Barrier::new(WRITERS);
    std::thread::scope(|scope| {
        scope.spawn(|| write_rows(&path, SECOND, &start));
        write_rows(&path, FIRST, &start);
    });
    let db = StateDb::open(&path).unwrap();
    for writer in [FIRST, SECOND] {
        let rows: i64 = db
            .read(|c| Ok(c.query_row(COUNT_BY_WRITER, [writer], |r| r.get(0))?))
            .unwrap();
        assert_eq!(rows, ROWS, "{writer}");
    }
}
