/// What one process of a scripted CLI prints and how it ends.
#[derive(Clone)]
pub struct Turn {
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub code: i32,
    pub hang: bool,
    /// The process exited but a grandchild keeps stdout open.
    pub linger: bool,
}

impl Turn {
    /// A process that prints `stdout` then exits with `code`.
    pub fn new(stdout: &str, code: i32) -> Self {
        Self {
            stdout: stdout.as_bytes().to_vec(),
            stderr: String::new(),
            code,
            hang: false,
            linger: false,
        }
    }

    /// A process that prints nothing and runs until killed.
    pub fn hanging() -> Self {
        Self::stalling("")
    }

    /// A process that printed `stdout`, then stalls until killed.
    pub fn stalling(stdout: &str) -> Self {
        Self {
            hang: true,
            ..Self::new(stdout, 0)
        }
    }
}
