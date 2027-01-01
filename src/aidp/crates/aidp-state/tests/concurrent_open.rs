//! The daemon and the CLI both open a brand-new state database at once: no open may fail.

use aidp_state::db::StateDb;
use std::path::Path;

const THREADS: usize = 8;
const ROUNDS: usize = 20;

fn open_and_check(path: &Path) {
    let db = StateDb::open(path).expect("a concurrent first open must not fail");
    assert!(db.schema_version().unwrap() >= 1);
}

#[test]
fn threads_open_a_fresh_database_together() {
    for round in 0..ROUNDS {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("state-{round}.db"));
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
