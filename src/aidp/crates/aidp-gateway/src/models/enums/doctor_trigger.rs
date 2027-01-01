use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// What made the doctor open an incident.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum DoctorTrigger {
        /// A flow ended `failed`.
        FlowFailed = "flow_failed",
        /// A flow ended `escalated` for a reason a human did not choose.
        FlowEscalated = "flow_escalated",
        /// A native run stopped `paused` (needs review, blocked, rejected reply, write out of scope).
        RunPaused = "run_paused",
        /// A step still `running` while its run ended, or with no live run, session or process.
        StepStuck = "step_stuck",
        /// A step `waiting_external` for too long.
        WaitingTooLong = "waiting_too_long",
        /// A ticket reached the cap of bugs and its test still fails (`bug_capped_stop`): not counted in the 24 h cap.
        BugsNotConverging = "bugs_not_converging",
    }
}
