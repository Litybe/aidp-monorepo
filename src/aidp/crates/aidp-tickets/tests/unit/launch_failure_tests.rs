use crate::models::enums::launch_failure::LaunchFailure;

/// Every variant's `as_str` must equal the dispatcher's documented stable
/// slug, unchanged across the daemon's state file, its HTTP API and the
/// docs.
#[test]
fn every_variant_serializes_to_its_stable_slug() {
    let cases = [
        (LaunchFailure::ProjectBusy, "project-busy"),
        (LaunchFailure::Vanished, "vanished"),
        (LaunchFailure::ChangedSincePlan, "changed-since-plan"),
        (LaunchFailure::NeedsRouting, "needs-routing"),
        (LaunchFailure::IllegalTransition, "illegal-transition"),
        (LaunchFailure::SaveFailed, "save-failed"),
        (LaunchFailure::InputsFileFailed, "inputs-file-failed"),
        (LaunchFailure::StartFailed, "start-failed"),
        (LaunchFailure::QueueRace, "queue-race"),
        (LaunchFailure::WorkspaceBusy, "workspace-busy"),
        (LaunchFailure::PrCheckFailed, "pr-check-failed"),
        (LaunchFailure::NoSlot, "no-slot"),
    ];
    for (reason, expected) in cases {
        assert_eq!(reason.as_str(), expected);
    }
}

/// `Display` must format identically to `as_str`, since callers build
/// journalled event strings (e.g. `queue-race:{queue_id}`) by interpolating
/// it directly.
#[test]
fn display_matches_as_str() {
    for reason in [
        LaunchFailure::ProjectBusy,
        LaunchFailure::Vanished,
        LaunchFailure::ChangedSincePlan,
        LaunchFailure::NeedsRouting,
        LaunchFailure::IllegalTransition,
        LaunchFailure::SaveFailed,
        LaunchFailure::InputsFileFailed,
        LaunchFailure::StartFailed,
        LaunchFailure::QueueRace,
        LaunchFailure::WorkspaceBusy,
    ] {
        assert_eq!(reason.to_string(), reason.as_str());
    }
}
