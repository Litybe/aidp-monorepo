//! The log text a piece of work writes on the current thread.

use tracing::Level;

use crate::recording_writer::RecordingWriter;

/// Runs `body` under a thread-local subscriber at `level` and returns what it wrote.
pub fn captured_logs(level: Level, body: impl FnOnce()) -> String {
    let writer = RecordingWriter::default();
    let sink = writer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_writer(move || sink.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, body);
    writer.text()
}

#[cfg(test)]
#[path = "../tests/unit/captured_logs_tests.rs"]
mod tests;
