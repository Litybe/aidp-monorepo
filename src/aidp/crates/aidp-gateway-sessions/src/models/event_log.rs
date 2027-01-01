use aidp_gateway_base::models::constants::session_events::{
    EVENT_FLUSH_COUNT, EVENT_FLUSH_INTERVAL,
};
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

/// One buffered append handle on a session's JSONL event file, opened on the first event and written every [`EVENT_FLUSH_COUNT`] events or [`EVENT_FLUSH_INTERVAL`].
#[derive(Debug)]
pub struct EventLog {
    path: PathBuf,
    writer: Option<BufWriter<File>>,
    pending: usize,
    flushed_at: Instant,
    opens: u64,
    writes: u64,
}

impl EventLog {
    pub fn new(path: PathBuf) -> EventLog {
        EventLog {
            path,
            writer: None,
            pending: 0,
            flushed_at: Instant::now(),
            opens: 0,
            writes: 0,
        }
    }

    /// Buffers one event line; the file is written when `flush_now`, or when the count or time bound is reached.
    pub fn append(&mut self, event: &Value, flush_now: bool) {
        self.append_line(event.to_string(), flush_now);
    }

    /// [`Self::append`] of an event already serialized.
    pub fn append_line(&mut self, mut line: String, flush_now: bool) {
        line.push('\n');
        if self.writer.is_none() && !self.open() {
            return;
        }
        let written = self
            .writer
            .as_mut()
            .map(|writer| writer.write_all(line.as_bytes()));
        if let Some(Err(error)) = written {
            self.writer = None;
            return self.warn(&error);
        }
        self.pending += 1;
        if flush_now
            || self.pending >= EVENT_FLUSH_COUNT
            || self.flushed_at.elapsed() >= EVENT_FLUSH_INTERVAL
        {
            self.flush();
        }
    }

    /// Writes every buffered line to the file.
    pub fn flush(&mut self) {
        let Some(writer) = self.writer.as_mut().filter(|_| self.pending > 0) else {
            return;
        };
        let result = writer.flush();
        self.pending = 0;
        self.flushed_at = Instant::now();
        self.writes += 1;
        if let Err(error) = result {
            self.writer = None;
            self.warn(&error);
        }
    }

    /// Writes what is buffered and releases the file handle, so the file can be deleted or renamed.
    pub fn close(&mut self) {
        self.flush();
        self.writer = None;
    }

    /// How many times the file was opened and how many times buffered lines were written to it.
    pub fn counts(&self) -> (u64, u64) {
        (self.opens, self.writes)
    }

    fn open(&mut self) -> bool {
        if let Some(dir) = self.path.parent() {
            aidp_gateway_base::store::ensure_dir(dir);
        }
        match OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            Ok(file) => {
                self.writer = Some(BufWriter::new(file));
                self.opens += 1;
                self.flushed_at = Instant::now();
                true
            }
            Err(error) => {
                self.warn(&error);
                false
            }
        }
    }

    fn warn(&self, error: &dyn std::fmt::Display) {
        tracing::warn!(path = %self.path.display(), error = %error, "{}", aidp_gateway_base::store::APPEND_FAILED_MESSAGE);
    }
}

impl Drop for EventLog {
    fn drop(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/event_log_tests.rs"]
mod tests;
