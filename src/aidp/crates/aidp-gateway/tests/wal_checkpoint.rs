//! A clean stop folds the write-ahead logs of the state and memory databases into their files.

use aidp_gateway::http::{serve_on, HttpConfig};
use aidp_testkit::TempWorkspace;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

const STATE_FILE: &str = "state.db";
const MEMORY_DIR: &str = "memory";
const MEMORY_FILE: &str = "memory.db";
const WAL_SUFFIX: &str = "-wal";
const INSERT_META: &str = "INSERT INTO meta (key, value) VALUES (?1, ?2)";
const INSERT_FILE: &str =
    "INSERT INTO files (project, source, path, hash, mtime, size) VALUES ('p', 's', ?1, 'h', 0, 0)";

fn wal_bytes(database: &Path) -> u64 {
    let mut wal = database.as_os_str().to_os_string();
    wal.push(WAL_SUFFIX);
    std::fs::metadata(PathBuf::from(wal)).map_or(0, |metadata| metadata.len())
}

#[test]
fn a_clean_stop_leaves_no_write_ahead_log() {
    let workspace = TempWorkspace::new("wal-checkpoint");
    let state_dir = workspace.path().to_path_buf();
    std::fs::write(state_dir.join(".defaults-seeded"), "").expect("seed marker");
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
    let handle = serve_on(
        listener,
        HttpConfig {
            state_dir: state_dir.clone(),
            vault_root: PathBuf::new(),
            hook_token: String::new(),
            ui_token: String::new(),
            read_only: false,
            allowed_origins: Vec::new(),
        },
    )
    .expect("serve");

    let database = aidp_state::StateDb::shared(&aidp_state::db_path(&state_dir)).unwrap();
    database
        .write(|transaction| {
            transaction.execute(INSERT_META, ["wal-probe", "1"])?;
            Ok(())
        })
        .unwrap();
    let memory = handle.app().memory.store().expect("memory store");
    memory
        .write(|transaction| {
            transaction
                .execute(INSERT_FILE, ["a.md"])
                .map_err(aidp_memory::MemoryError::from)?;
            Ok(())
        })
        .expect("memory write");
    let state_file = state_dir.join(STATE_FILE);
    let memory_file = state_dir.join(MEMORY_DIR).join(MEMORY_FILE);
    assert!(wal_bytes(&state_file) > 0, "the write must be in the log");
    assert!(wal_bytes(&memory_file) > 0, "the write must be in the log");

    handle.stop();

    assert_eq!(wal_bytes(&state_file), 0);
    assert_eq!(wal_bytes(&memory_file), 0);
    drop(memory);
    drop(database);
}
