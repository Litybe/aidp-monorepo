use std::fmt;

/// Why the dispatcher did not launch a candidate this tick, or gave up on a
/// launch attempt already in flight. Distinct from `crate::plan::PlanSkipReason`,
/// which classifies why `plan` never selected a candidate for launch in the
/// first place; this enum instead names the failure modes of actually
/// executing a launch the plan already selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchFailure {
    /// The candidate's project already has a session running.
    ProjectBusy,
    /// The ticket note no longer exists when re-read before launch.
    Vanished,
    /// The ticket was edited after the plan was built, so the plan is stale.
    ChangedSincePlan,
    /// The candidate's service has no routed project.
    NeedsRouting,
    /// The queued transition is not legal from the ticket's current status.
    IllegalTransition,
    /// Saving the ticket as queued failed.
    SaveFailed,
    /// Writing the pipeline inputs file failed.
    InputsFileFailed,
    /// `SessionManager::start` returned an error.
    StartFailed,
    /// The session was requeued behind a race with another launch.
    QueueRace,
    /// A native run already occupies the candidate's workspace.
    WorkspaceBusy,
    /// `launch: flow` is set but no flow engine is attached.
    FlowUnavailable,
    /// The ticket's delivery flow is active, so the flow owns it.
    FlowActive,
    /// `gh` failed while looking for an existing pull request of a GitHub project.
    PrCheckFailed,
    /// The dispatcher's own slot ceiling is full.
    NoSlot,
}

impl LaunchFailure {
    /// The stable wire slug for this reason, unchanged across the daemon's
    /// state file, its HTTP API and the docs.
    pub const fn as_str(&self) -> &'static str {
        match self {
            LaunchFailure::ProjectBusy => "project-busy",
            LaunchFailure::Vanished => "vanished",
            LaunchFailure::ChangedSincePlan => "changed-since-plan",
            LaunchFailure::NeedsRouting => "needs-routing",
            LaunchFailure::IllegalTransition => "illegal-transition",
            LaunchFailure::SaveFailed => "save-failed",
            LaunchFailure::InputsFileFailed => "inputs-file-failed",
            LaunchFailure::StartFailed => "start-failed",
            LaunchFailure::QueueRace => "queue-race",
            LaunchFailure::WorkspaceBusy => "workspace-busy",
            LaunchFailure::FlowUnavailable => "flow-unavailable",
            LaunchFailure::FlowActive => "owned-by-flow",
            LaunchFailure::PrCheckFailed => "pr-check-failed",
            LaunchFailure::NoSlot => "no-slot",
        }
    }
}

impl fmt::Display for LaunchFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
