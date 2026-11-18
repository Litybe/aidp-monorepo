//! The daemon and the CLI both open a brand-new memory database at once: the schema is applied once.

use aidp_memory::MemoryStore;
use std::path::Path;
use std::process::Command;

const CHILD_DB_ENV: &str = "AIDP_MEMORY_TEST_CHILD_DB";
const TEST_NAME: &str = "concurrent_open::two_processes_open_a_fresh_database_together";
const EXACT_FLAG: &str = "--exact";
const NOCAPTURE_FLAG: &str = "--nocapture";
const AIDP_PREFIX: &str = "AIDP_";
const THREADS: usize = 8;
const ROUNDS: usize = 20;

fn open_and_check(path: &Path) {
    let store = MemoryStore::open(path).expect("a concurrent first open must not fail");
    assert!(store.schema_version().unwrap() >= 1);
}

#[test]
fn threads_open_a_fresh_database_together() {
    for round in 0..ROUNDS {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("memory-{round}.db"));
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(THREADS));
        let handles: Vec<_> = (0..THREADS)
            .map(|_| {
                let (path, barrier) = (path.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    open_and_check(&path);
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    }
}

#[test]
fn two_processes_open_a_fresh_database_together() {
    if let Ok(child_path) = std::env::var(CHILD_DB_ENV) {
        open_and_check(Path::new(&child_path));
        return;
    }
    for round in 0..ROUNDS {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("memory-{round}.db"));
        let mut command = Command::new(std::env::current_exe().unwrap());
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with(AIDP_PREFIX) {
                command.env_remove(name);
            }
        }
        let mut child = command
            .args([TEST_NAME, EXACT_FLAG, NOCAPTURE_FLAG])
            .env(CHILD_DB_ENV, &path)
            .spawn()
            .unwrap();
        open_and_check(&path);
        assert!(child.wait().unwrap().success(), "round {round}");
    }
}
