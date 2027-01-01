//! The port the squad reads, the rate limit and the attachments run `gh` through.

use crate::gh::{gh_stdout, injected_runner, with_runner};
use crate::models::constants::gh_args::API_COMMAND;
use crate::IntegrationError;
use aidp_core::process_runner::ProcessRunner;
use std::sync::Arc;

/// Runs `gh` with the given arguments and returns its stdout, or an upstream failure.
/// `Sync`: independent calls run on several threads at once.
pub trait GhRunner: Sync {
    fn run(&self, args: &[String]) -> Result<String, IntegrationError>;
}

/// The real runner: spawns `gh` on whichever thread calls it, through the runner
/// injected in the thread that built it.
pub struct OsGhRunner {
    injected: Option<Arc<dyn ProcessRunner>>,
}

impl OsGhRunner {
    pub fn new() -> Self {
        Self {
            injected: injected_runner(),
        }
    }
}

impl Default for OsGhRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl GhRunner for OsGhRunner {
    fn run(&self, args: &[String]) -> Result<String, IntegrationError> {
        let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
        let call = || gh_stdout(API_COMMAND, &borrowed).map_err(IntegrationError::upstream_from);
        match &self.injected {
            Some(runner) => with_runner(Arc::clone(runner), call),
            None => call(),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/gh_runner_tests.rs"]
mod tests;
