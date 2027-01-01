use crate::models::pr_fix_pull::PrFixPull;
use crate::models::pr_fix_thread_input::PrFixThreadInput;
use aidp_integrations::models::review_threads::ReviewThreads;

/// A fix request past its gates: the PR, its thread document and the selection split by state.
pub(crate) struct AdmittedFix {
    pub(crate) pull: PrFixPull,
    pub(crate) document: ReviewThreads,
    pub(crate) open_threads: Vec<PrFixThreadInput>,
    pub(crate) dropped_threads: Vec<String>,
}
