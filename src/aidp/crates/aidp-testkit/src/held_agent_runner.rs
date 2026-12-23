//! A runner for tests that launch a session: `git` in memory, and a `claude` that stays alive.

use std::io::{Read, Write};
use std::path::Path;
use std::process::Output;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};

use crate::models::constants::agent_programs::CLAUDE_PROGRAM;
use crate::FakeGit;

const HELD_POLL: Duration = Duration::from_millis(20);

/// Answers `git` from `FakeGit` and spawns a silent `claude` living until killed.
/// Every other program is refused by `FakeGit`.
#[derive(Default)]
pub struct HeldAgentRunner {
    git: FakeGit,
}

impl HeldAgentRunner {
    pub fn new(git: FakeGit) -> Self {
        Self { git }
    }
}

impl ProcessRunner for HeldAgentRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        self.git.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let program = Path::new(&spec.program).file_stem();
        if program.is_some_and(|name| name == CLAUDE_PROGRAM) {
            return Ok(Box::new(HeldChild::default()));
        }
        self.git.spawn(spec)
    }
}

#[derive(Default)]
struct HeldChild {
    killed: Arc<AtomicBool>,
}

struct HeldStdout(Arc<AtomicBool>);

impl Read for HeldStdout {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        while !self.0.load(Ordering::SeqCst) {
            std::thread::sleep(HELD_POLL);
        }
        Ok(0)
    }
}

impl SpawnedChild for HeldChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        Some(Box::new(HeldStdout(self.killed.clone())))
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        Some(Box::new(std::io::sink()))
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        while !self.killed.load(Ordering::SeqCst) {
            std::thread::sleep(HELD_POLL);
        }
        Ok(0)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self.killed.load(Ordering::SeqCst).then_some(0))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/held_agent_runner_tests.rs"]
mod tests;
