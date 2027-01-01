//! A runner for tests that launch a session: `git` in memory, and a `claude` that stays alive.

use aidp_agents::config::CLAUDE_PROGRAM;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Output;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use aidp_util::sync::lock;

use crate::fake_git::FakeGit;

const HELD_POLL: Duration = Duration::from_millis(20);

/// What the test steers and observes across the children.
#[derive(Default)]
struct Probe {
    launches: Mutex<Vec<Vec<String>>>,
    kills: Mutex<Vec<Arc<AtomicBool>>>,
    close_stdout: AtomicBool,
    stall_next_stdin: AtomicBool,
    stdin_released: AtomicBool,
    stalled_writes: AtomicUsize,
    exit_polls: AtomicUsize,
}

/// Answers `git` from `FakeGit` and spawns a silent `claude` living until killed.
/// Every other program is refused by `FakeGit`.
#[derive(Default)]
pub struct HeldAgentRunner {
    git: FakeGit,
    probe: Arc<Probe>,
}

impl HeldAgentRunner {
    pub fn new(git: FakeGit) -> Self {
        Self {
            git,
            probe: Arc::default(),
        }
    }

    /// The arguments of every `claude` spawned, in order.
    pub fn launches(&self) -> Vec<Vec<String>> {
        lock(&self.probe.launches).clone()
    }

    /// The `claude` children nobody killed yet.
    pub fn alive(&self) -> usize {
        lock(&self.probe.kills)
            .iter()
            .filter(|killed| !killed.load(Ordering::SeqCst))
            .count()
    }

    /// The children spawned from now on have their stdout already at its end.
    pub fn close_stdout_early(&self) {
        self.probe.close_stdout.store(true, Ordering::SeqCst);
    }

    /// The next child never drains its stdin until [`Self::release_stdin`] or its kill.
    pub fn stall_next_stdin(&self) {
        self.probe.stall_next_stdin.store(true, Ordering::SeqCst);
    }

    pub fn release_stdin(&self) {
        self.probe.stdin_released.store(true, Ordering::SeqCst);
    }

    /// The writes that reached a stalled stdin.
    pub fn stalled_writes(&self) -> usize {
        self.probe.stalled_writes.load(Ordering::SeqCst)
    }

    /// How many times a child was asked whether it exited.
    pub fn exit_polls(&self) -> usize {
        self.probe.exit_polls.load(Ordering::SeqCst)
    }
}

impl ProcessRunner for HeldAgentRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        self.git.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let program = Path::new(&spec.program).file_stem();
        if program.is_none_or(|name| name != CLAUDE_PROGRAM) {
            return self.git.spawn(spec);
        }
        let child = HeldChild {
            killed: Arc::default(),
            stalled: self.probe.stall_next_stdin.swap(false, Ordering::SeqCst),
            probe: self.probe.clone(),
        };
        lock(&self.probe.launches).push(spec.args.clone());
        lock(&self.probe.kills).push(child.killed.clone());
        Ok(Box::new(child))
    }
}

struct HeldChild {
    killed: Arc<AtomicBool>,
    stalled: bool,
    probe: Arc<Probe>,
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

struct StalledStdin {
    killed: Arc<AtomicBool>,
    probe: Arc<Probe>,
}

impl Write for StalledStdin {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.probe.stalled_writes.fetch_add(1, Ordering::SeqCst);
        while !self.probe.stdin_released.load(Ordering::SeqCst) {
            if self.killed.load(Ordering::SeqCst) {
                return Err(std::io::ErrorKind::BrokenPipe.into());
            }
            std::thread::sleep(HELD_POLL);
        }
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl SpawnedChild for HeldChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        if self.probe.close_stdout.load(Ordering::SeqCst) {
            return Some(Box::new(std::io::empty()));
        }
        Some(Box::new(HeldStdout(self.killed.clone())))
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        if self.stalled {
            return Some(Box::new(StalledStdin {
                killed: self.killed.clone(),
                probe: self.probe.clone(),
            }));
        }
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
        self.probe.exit_polls.fetch_add(1, Ordering::SeqCst);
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
