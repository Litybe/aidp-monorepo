use super::recording_writer::RecordingWriter;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use std::io::{Cursor, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const UNEXPECTED_OUTPUT: &str = "unexpected output call in held fixture";
const HELD_POLL: Duration = Duration::from_millis(10);

/// What one spawned process prints and how it ends once its output is read.
#[derive(Clone)]
pub struct HeldScript {
    pub stdout: Vec<u8>,
    pub exit_code: i32,
    pub hold: bool,
}

impl HeldScript {
    /// A process that prints `stdout`, then exits with `exit_code` at once.
    pub fn ending(stdout: &str, exit_code: i32) -> Self {
        Self {
            stdout: stdout.as_bytes().to_vec(),
            exit_code,
            hold: false,
        }
    }

    /// A process that prints `stdout`, then stays alive until it is killed.
    pub fn held(stdout: &str) -> Self {
        Self {
            stdout: stdout.as_bytes().to_vec(),
            exit_code: 0,
            hold: true,
        }
    }
}

struct HeldStdout {
    script: Cursor<Vec<u8>>,
    killed: Arc<AtomicBool>,
    hold: bool,
}

impl Read for HeldStdout {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.script.read(buffer)?;
        if count > 0 || !self.hold {
            return Ok(count);
        }
        while !self.killed.load(Ordering::SeqCst) {
            thread::sleep(HELD_POLL);
        }
        Ok(0)
    }
}

struct HeldChild {
    stdout: Option<HeldStdout>,
    stdin: RecordingWriter,
    killed: Arc<AtomicBool>,
    hold: bool,
    exit_code: i32,
}

impl SpawnedChild for HeldChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout
            .take()
            .map(|stdout| Box::new(stdout) as Box<dyn Read + Send>)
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
        let ended = !self.hold || self.killed.load(Ordering::SeqCst);
        Ok(ended.then_some(self.exit_code))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        self.killed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Spawns one scripted process per call, in order, and records each one's spec and stdin.
pub struct HeldRunner {
    scripts: Mutex<Vec<HeldScript>>,
    pub specs: Mutex<Vec<ProcessSpec>>,
    pub stdins: Mutex<Vec<RecordingWriter>>,
}

impl HeldRunner {
    /// A runner whose n-th spawn plays the n-th script; the last script repeats once exhausted.
    pub fn new(scripts: Vec<HeldScript>) -> Self {
        Self {
            scripts: Mutex::new(scripts),
            specs: Mutex::new(Vec::new()),
            stdins: Mutex::new(Vec::new()),
        }
    }

    pub fn spawned(&self) -> usize {
        self.specs.lock().unwrap().len()
    }

    /// What the n-th process received on stdin, as text.
    pub fn stdin_text(&self, index: usize) -> String {
        let stdins = self.stdins.lock().unwrap();
        let bytes = stdins[index].0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }
}

impl ProcessRunner for HeldRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        Err(std::io::Error::other(UNEXPECTED_OUTPUT))
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let script = {
            let mut scripts = self.scripts.lock().unwrap();
            if scripts.len() > 1 {
                scripts.remove(0)
            } else {
                scripts[0].clone()
            }
        };
        self.specs.lock().unwrap().push(spec.clone());
        let stdin = RecordingWriter::default();
        self.stdins.lock().unwrap().push(stdin.clone());
        let killed = Arc::new(AtomicBool::new(false));
        Ok(Box::new(HeldChild {
            stdout: Some(HeldStdout {
                script: Cursor::new(script.stdout),
                killed: killed.clone(),
                hold: script.hold,
            }),
            stdin,
            killed,
            hold: script.hold,
            exit_code: script.exit_code,
        }))
    }
}
