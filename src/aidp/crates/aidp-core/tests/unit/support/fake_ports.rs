//! The process port over the in-memory `git`, for unit tests: nothing is spawned.
//! The testkit's fake implements the traits of another copy of this crate.

use std::path::{Path, PathBuf};
use std::process::Output;

use aidp_testkit::fake_git::FakeGit;

use crate::clock::SystemClock;
use crate::cost::PriceTable;
use crate::git::GitRunner;
use crate::id::SystemIdGen;
use crate::models::no_usage::NoUsage;
use crate::models::run_state::RunPorts;
use crate::models::vault::Vault;
use crate::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use crate::{models::run_state::RunState, run::init_with};
use aidp_util::programs::GIT_PROGRAM as PROGRAM_GIT;

const REFUSED: &str = "unit tests start no process";

#[derive(Default)]
pub(crate) struct FakeRunner(pub(crate) FakeGit);

impl ProcessRunner for FakeRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        if spec.program != PROGRAM_GIT {
            return Err(std::io::Error::other(REFUSED));
        }
        let cwd = spec.cwd.clone().unwrap_or_else(|| PathBuf::from("."));
        Ok(self.0.exec(&cwd, &spec.args))
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other(REFUSED))
    }
}

/// [`crate::run::init`] over an empty in-memory `git`.
pub(crate) fn init(
    pipeline_path: &Path,
    workspace_root: &Path,
    inputs: serde_json::Value,
    vault: Option<&Vault>,
) -> anyhow::Result<RunState> {
    let runner = FakeRunner::default();
    let prices = PriceTable::from_env_or_embedded();
    let ports = RunPorts {
        clock: &SystemClock,
        ids: &SystemIdGen,
        git: &GitRunner(&runner),
        prices: &prices,
        usage: &NoUsage,
        runner: &runner,
    };
    init_with(pipeline_path, workspace_root, inputs, vault, &ports)
}
