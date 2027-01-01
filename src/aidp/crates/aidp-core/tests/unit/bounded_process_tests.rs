use super::*;
use crate::models::constants::process::DEFAULT_PROCESS_TIMEOUT;
use std::io::{Cursor, Write};

struct FakeChild {
    stdout: Vec<u8>,
    exit: Option<i32>,
    killed: bool,
}

impl SpawnedChild for FakeChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(std::mem::take(&mut self.stdout))))
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.exit.unwrap_or(-1))
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.exit)
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.killed = true;
        Ok(())
    }
}

#[test]
fn a_child_past_the_spec_timeout_is_stopped_with_a_typed_error() {
    let mut spec = ProcessSpec::new("git");
    assert_eq!(spec.timeout, Some(DEFAULT_PROCESS_TIMEOUT));
    spec.timeout = Some(Duration::from_millis(10));
    let mut child = FakeChild {
        stdout: Vec::new(),
        exit: None,
        killed: false,
    };
    let error = finish_whole(&mut child, &spec).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
    let inner = error.get_ref().and_then(|inner| inner.downcast_ref());
    assert!(matches!(inner, Some(ProcessTimedOut { .. })));
    assert!(child.killed);
}

#[test]
fn the_output_of_a_spec_is_never_truncated() {
    let length = MAX_CAPTURED_BYTES * 2 + 1;
    let mut child = FakeChild {
        stdout: vec![7u8; length],
        exit: Some(0),
        killed: false,
    };
    let finished = finish_whole(&mut child, &ProcessSpec::new("git")).unwrap();
    assert_eq!(finished.stdout.len(), length);
}
