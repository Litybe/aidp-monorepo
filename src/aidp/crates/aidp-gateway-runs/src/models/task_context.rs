use crate::models::isolation_setup::IsolationSetup;
use aidp_core::models::stage_spec::StageSpec;
use aidp_core::plan::Schedule;
use std::path::Path;

/// What every task of one plan stage runs with.
pub struct TaskContext<'a> {
    pub spec: &'a StageSpec,
    pub schedule: &'a Schedule,
    pub stage_dir: &'a Path,
    pub base: &'a str,
    /// The stage has a single task, which runs as the stage itself.
    pub alone: bool,
    pub isolation: Option<IsolationSetup<'a>>,
}
