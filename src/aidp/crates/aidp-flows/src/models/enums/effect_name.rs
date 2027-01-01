use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Name of an effect, as it appears in the effect id.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum EffectName {
        RunAction = "run_action",
        StartPipeline = "start_pipeline",
        CancelSession = "cancel_session",
        CreateInbox = "create_inbox",
        ResolveInbox = "resolve_inbox",
        StartWait = "start_wait",
        Journal = "journal",
        Emit = "emit",
    }
}
