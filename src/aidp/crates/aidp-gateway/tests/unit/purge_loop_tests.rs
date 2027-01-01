use super::*;
use aidp_core::models::run_record::NativeColumns;
use aidp_core::{
    models::run_state::RunState,
    run::{purge_details, save_in},
};
use aidp_state::db::StateDb;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const BACKLOG: usize = 450;
const NEWEST: &str = "run-449";

fn timing() -> PurgeTiming {
    PurgeTiming {
        first_delay: Duration::ZERO,
        batch_pause: Duration::ZERO,
        period: Duration::from_secs(3600),
    }
}

fn database_with_backlog() -> Arc<StateDb> {
    let database = Arc::new(StateDb::open_in_memory().unwrap());
    for index in 0..BACKLOG {
        let run_id = format!("run-{index}");
        let state = RunState {
            run_id: run_id.clone(),
            ..Default::default()
        };
        let columns = NativeColumns {
            status: "done".into(),
            is_final: true,
            ended_at: None,
            json: format!("{{\"runId\":\"{run_id}\",\"status\":\"done\"}}"),
        };
        save_in(&database, &state, Some(&columns)).unwrap();
    }
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET ended_at_ms = 1 + CAST(substr(run_id, 5) AS INTEGER)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    database
}

fn purged_count(database: &StateDb) -> i64 {
    database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM runs WHERE detail_purged = 1",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap()
}

#[test]
fn a_backlog_is_fully_purged_in_batches_without_a_restart() {
    let database = database_with_backlog();
    let batches = Arc::new(AtomicUsize::new(0));
    let step: PurgeStep = {
        let (database, batches) = (database.clone(), batches.clone());
        Box::new(move || {
            batches.fetch_add(1, Ordering::SeqCst);
            purge_details(&database, i64::MAX, SESSION_PURGE_BATCH)
                .unwrap()
                .len()
        })
    };
    let total = run_pass(&[step], &timing(), &Shutdown::new());
    assert_eq!(total, BACKLOG);
    assert_eq!(batches.load(Ordering::SeqCst), 3);
    assert_eq!(purged_count(&database), BACKLOG as i64);
}

#[test]
fn a_run_that_turned_live_between_two_batches_is_skipped() {
    let database = database_with_backlog();
    let calls = Arc::new(AtomicUsize::new(0));
    let step: PurgeStep = {
        let (database, calls) = (database.clone(), calls.clone());
        Box::new(move || {
            if calls.fetch_add(1, Ordering::SeqCst) == 1 {
                database
                    .write(|transaction| {
                        transaction.execute(
                            "UPDATE runs SET is_final = 0, status = 'running', ended_at_ms = NULL WHERE run_id = ?1",
                            [NEWEST],
                        )?;
                        Ok(())
                    })
                    .unwrap();
            }
            purge_details(&database, i64::MAX, SESSION_PURGE_BATCH)
                .unwrap()
                .len()
        })
    };
    assert_eq!(run_pass(&[step], &timing(), &Shutdown::new()), BACKLOG - 1);
    let live: (bool, i64) = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT detail_purged, (SELECT COUNT(*) FROM runs WHERE detail_purged = 1) FROM runs WHERE run_id = ?1",
                [NEWEST],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?)
        })
        .unwrap();
    assert_eq!(live, (false, BACKLOG as i64 - 1));
}

#[test]
fn shutdown_stops_the_loop_during_its_first_delay_and_between_passes_and_batches() {
    let shutdown = Arc::new(Shutdown::new());
    let waiting = spawn(
        Vec::new(),
        PurgeTiming {
            first_delay: Duration::from_secs(3600),
            ..timing()
        },
        shutdown.clone(),
    );
    let sleeping = spawn(Vec::new(), timing(), shutdown.clone());
    let full: PurgeStep = Box::new(|| SESSION_PURGE_BATCH);
    let busy = spawn(
        vec![full],
        PurgeTiming {
            batch_pause: Duration::from_secs(3600),
            ..timing()
        },
        shutdown.clone(),
    );
    let started = Instant::now();
    shutdown.set();
    for handle in [waiting, sleeping, busy] {
        handle.join().unwrap();
    }
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_pass_stops_before_its_next_batch_once_shutdown_is_set() {
    let shutdown = Shutdown::new();
    let step: PurgeStep = Box::new(|| panic!("no batch may run"));
    let counted: Vec<PurgeStep> = vec![step];
    shutdown.set();
    assert_eq!(run_pass(&counted, &timing(), &shutdown), 0);
}
