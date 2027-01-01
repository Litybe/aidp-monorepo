use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Where an incident of the doctor stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    #[cfg_attr(feature = "ts", ts(rename = "DoctorStatus"))]
    pub enum DoctorIncidentStatus {
        /// Detected; the investigation has not started yet.
        Detected = "detected",
        /// The investigation run is going.
        Investigating = "investigating",
        /// The allowed action ran and succeeded.
        Fixed = "fixed",
        /// The allowed action ran and failed.
        ActionFailed = "action_failed",
        /// The diagnosis asks for a human, or its confidence is too low.
        NeedsHuman = "needs_human",
        /// The diagnosis proposed an action outside the allowed list, or one whose precondition fails.
        Refused = "refused",
        /// The diagnosis found nothing to do.
        NoAction = "no_action",
        /// The investigation run failed or gave no readable diagnosis. Never retried.
        InvestigationFailed = "investigation_failed",
        /// The ticket already had its investigations of the last 24 hours.
        Capped = "capped",
    }
}
