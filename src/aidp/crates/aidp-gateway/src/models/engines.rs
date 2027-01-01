use crate::automations::AutomationEngine;
use crate::presets::Presets;
use std::sync::Arc;

/// The running engines of a daemon and the threads its stop joins.
pub(crate) struct Engines {
    pub(crate) native_runs: Arc<crate::native_runs::NativeRunManager>,
    pub(crate) launcher: Arc<crate::launcher::RunLauncher>,
    pub(crate) automations: Arc<AutomationEngine>,
    pub(crate) presets: Arc<Presets>,
    pub(crate) dispatcher: Arc<crate::dispatcher::Dispatcher>,
    pub(crate) pr_status: Arc<crate::prs::PrStatusCache>,
    pub(crate) flows: Option<Arc<crate::flows::FlowEngine>>,
    pub(crate) flows_background: Option<crate::flows::recovery::Background>,
    pub(crate) purge_thread: std::thread::JoinHandle<()>,
}
