use std::io::{Cursor, Read, Write};

use aidp_core::process_runner::SpawnedChild;

use crate::recording_writer::RecordingWriter;

/// A child that already exited with `exit_code`: `stdout` is what it printed, `stdin` keeps what
/// it was given.
#[derive(Default)]
pub struct ScriptedChild {
    pub stdout: Vec<u8>,
    pub stdin: RecordingWriter,
    pub exit_code: i32,
}

impl SpawnedChild for ScriptedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(std::mem::take(&mut self.stdout))))
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(self.stdin.clone()))
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.exit_code)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(Some(self.exit_code))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
