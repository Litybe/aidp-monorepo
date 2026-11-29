//! Records the SQL statements the current thread runs, so a test can count what a code path
//! asks the database instead of counting closures. Compiled only with the `statement-trace` feature,
//! which test builds turn on; recording is off until [`start`] is called.

use rusqlite::trace::{TraceEvent, TraceEventCodes};
use rusqlite::Connection;
use std::cell::RefCell;

thread_local! {
    static RECORDED: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Starts recording the statements run by this thread, dropping any earlier recording.
pub fn start() {
    RECORDED.with(|recorded| *recorded.borrow_mut() = Some(Vec::new()));
}

/// Stops recording and returns the statements this thread ran since [`start`].
pub fn finish() -> Vec<String> {
    RECORDED.with(|recorded| recorded.borrow_mut().take().unwrap_or_default())
}

fn record(event: TraceEvent<'_>) {
    if let TraceEvent::Stmt(_, sql) = event {
        RECORDED.with(|recorded| {
            if let Some(statements) = recorded.borrow_mut().as_mut() {
                statements.push(sql.to_string());
            }
        });
    }
}

pub(crate) fn install(connection: &mut Connection) -> rusqlite::Result<()> {
    connection.trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, Some(record))
}
