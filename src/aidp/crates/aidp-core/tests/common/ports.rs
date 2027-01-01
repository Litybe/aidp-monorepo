//! `run::init` and `run::reconcile` over the in-memory `git`: nothing is spawned.

use aidp_core::clock::SystemClock;
use aidp_core::cost::PriceTable;
use aidp_core::git::GitRunner;
use aidp_core::id::SystemIdGen;
use aidp_core::models::no_usage::NoUsage;
use aidp_core::models::vault::Vault;
use aidp_core::{
    models::run_state::{RunPorts, RunState},
    run::{init_with, reconcile_with},
};
use aidp_testkit::fake_git::FakeGit;
use std::path::Path;

/// The production ports, with `fake` standing for `git` and refusing every other program.
pub fn with_ports<T>(fake: &FakeGit, action: impl FnOnce(&RunPorts) -> T) -> T {
    let prices = PriceTable::from_env_or_embedded();
    action(&RunPorts {
        clock: &SystemClock,
        ids: &SystemIdGen,
        git: &GitRunner(fake),
        prices: &prices,
        usage: &NoUsage,
        runner: fake,
    })
}

pub fn init(
    pipeline_path: &Path,
    workspace_root: &Path,
    inputs: serde_json::Value,
    vault: Option<&Vault>,
) -> anyhow::Result<RunState> {
    with_ports(&FakeGit::new(), |ports| {
        init_with(pipeline_path, workspace_root, inputs, vault, ports)
    })
}

pub fn reconcile(state: &mut RunState, result: &serde_json::Value) -> anyhow::Result<Vec<String>> {
    reconcile_in(&FakeGit::new(), state, result)
}

/// [`reconcile`] reading the repository `fake` holds.
pub fn reconcile_in(
    fake: &FakeGit,
    state: &mut RunState,
    result: &serde_json::Value,
) -> anyhow::Result<Vec<String>> {
    with_ports(fake, |ports| reconcile_with(state, result, ports))
}
