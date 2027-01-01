//! A `ProcessRunner` for the CLI providers that run one process per turn.

use std::collections::VecDeque;
use std::io::{Cursor, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aidp_agents::AgentEvent;
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};

use crate::models::turn::Turn;
use crate::recording_writer::RecordingWriter;
use crate::wait::wait_for;

const HANG_POLL: Duration = Duration::from_millis(5);
const STDIN_WAIT: Duration = Duration::from_secs(5);
const KILLED_CODE: i32 = -1;

/// Plays one `Turn` per spawned process and records what each one was started with and given.
#[derive(Default)]
pub struct TurnRunner {
    pub turns: Mutex<VecDeque<Turn>>,
    pub specs: Mutex<Vec<ProcessSpec>>,
    pub stdins: Mutex<Vec<RecordingWriter>>,
    pub kills: Arc<AtomicUsize>,
    pub reaped: Arc<AtomicUsize>,
    /// When set, every spawn fails with this message.
    pub refuse_spawn: Option<&'static str>,
}

impl TurnRunner {
    /// A runner that plays `turns` in order.
    pub fn new(turns: Vec<Turn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
            ..Self::default()
        }
    }

    /// What process `index` read on stdin, waiting for it to be written.
    pub fn stdin_of(&self, index: usize) -> String {
        wait_for(&format!("no stdin for process {index}"), STDIN_WAIT, || {
            let sinks = self.stdins.lock().unwrap();
            sinks
                .get(index)
                .map(RecordingWriter::text)
                .filter(|text| !text.is_empty())
        })
    }

    /// The arguments of process `index`.
    pub fn args_of(&self, index: usize) -> Vec<String> {
        self.specs.lock().unwrap()[index].args.clone()
    }
}

/// The result text of the first failed turn of `events`.
pub fn failed_turn(events: &[AgentEvent]) -> Option<&str> {
    events.iter().find_map(|event| match event {
        AgentEvent::TurnEnded {
            is_error: true,
            result,
            ..
        } => Some(result.as_str()),
        _ => None,
    })
}

impl ProcessRunner for TurnRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other("output is not used by sessions"))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        if let Some(refusal) = self.refuse_spawn {
            return Err(std::io::Error::other(refusal));
        }
        self.specs.lock().unwrap().push(spec.clone());
        let turn = self
            .turns
            .lock()
            .unwrap()
            .pop_front()
            .expect("a scripted turn");
        let killed = Arc::new(AtomicBool::new(false));
        let stdin = RecordingWriter::default();
        self.stdins.lock().unwrap().push(stdin.clone());
        let stdout: Box<dyn Read + Send> = if turn.hang || turn.linger {
            Box::new(Cursor::new(turn.stdout.clone()).chain(HangingReader(killed.clone())))
        } else {
            Box::new(Cursor::new(turn.stdout.clone()))
        };
        Ok(Box::new(TurnChild {
            stdout: Some(stdout),
            stdin: Some(Box::new(stdin)),
            turn,
            killed,
            kills: self.kills.clone(),
            reaped: self.reaped.clone(),
        }))
    }
}

struct HangingReader(Arc<AtomicBool>);

impl Read for HangingReader {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        while !self.0.load(Ordering::SeqCst) {
            std::thread::sleep(HANG_POLL);
        }
        Ok(0)
    }
}

struct TurnChild {
    stdout: Option<Box<dyn Read + Send>>,
    stdin: Option<Box<dyn Write + Send>>,
    turn: Turn,
    killed: Arc<AtomicBool>,
    kills: Arc<AtomicUsize>,
    reaped: Arc<AtomicUsize>,
}

impl SpawnedChild for TurnChild {
    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(Cursor::new(self.turn.stderr.clone().into_bytes())))
    }

    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout.take()
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        self.stdin.take()
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.turn.code)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        if self.killed.load(Ordering::SeqCst) {
            return Ok(Some(KILLED_CODE));
        }
        if self.turn.hang {
            return Ok(None);
        }
        self.reaped.fetch_add(1, Ordering::SeqCst);
        Ok(Some(self.turn.code))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.kills.fetch_add(1, Ordering::SeqCst);
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/turn_runner_tests.rs"]
mod tests;
