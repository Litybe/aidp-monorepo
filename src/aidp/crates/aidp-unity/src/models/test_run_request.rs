use super::constants::report::{
    DEFAULT_MAX_FLAKY_RERUNS, DEFAULT_POLL_MILLIS, DEFAULT_TIMEOUT_SECONDS,
};
use super::enums::{TestMode, TestPlatform};
use std::path::PathBuf;

/// What `run_tests` needs: where and how to run, what to run, where to write.
#[derive(Debug, Clone)]
pub struct TestRunRequest {
    pub mode: TestMode,
    pub platform: TestPlatform,
    pub project: PathBuf,
    pub editor: Option<PathBuf>,
    pub out_dir: PathBuf,
    pub known_failures: Option<PathBuf>,
    pub filter: Vec<String>,
    pub timeout_seconds: u64,
    pub max_flaky_reruns: u32,
    pub poll_millis: u64,
    /// Folder of the live progress files of a CI run (batch mode).
    pub progress_dir: Option<PathBuf>,
}

impl TestRunRequest {
    pub fn new(mode: TestMode, platform: TestPlatform, project: PathBuf, out_dir: PathBuf) -> Self {
        TestRunRequest {
            mode,
            platform,
            project,
            editor: None,
            out_dir,
            known_failures: None,
            filter: Vec::new(),
            timeout_seconds: DEFAULT_TIMEOUT_SECONDS,
            max_flaky_reruns: DEFAULT_MAX_FLAKY_RERUNS,
            poll_millis: DEFAULT_POLL_MILLIS,
            progress_dir: None,
        }
    }
}
