use std::io::Write;
use std::sync::{Arc, Mutex};

/// A `Write` sink that keeps every byte written, shared between clones.
#[derive(Clone, Default)]
pub struct RecordingWriter(pub Arc<Mutex<Vec<u8>>>);

impl RecordingWriter {
    /// Everything written so far, invalid UTF-8 replaced.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl Write for RecordingWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/recording_writer_tests.rs"]
mod tests;
