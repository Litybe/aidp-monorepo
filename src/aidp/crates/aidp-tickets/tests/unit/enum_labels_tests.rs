use crate::model::{Actor, Phase, Priority, Source, Status};
use crate::models::enums::{
    adoption_reason::AdoptionReason, budget_route::BudgetRoute, issue_state::IssueState,
    launch_detail::LaunchDetail, pr_state::PrState,
};
use crate::models::track::Track;

#[test]
fn ledger_and_config_spellings_are_frozen() {
    assert_eq!(
        AdoptionReason::LABELS,
        ["adopted", "adopted-merged", "adopt"]
    );
    assert_eq!(BudgetRoute::LABELS, ["code", "art", "map", "doc", "audio"]);
    assert_eq!(IssueState::LABELS, ["open", "closed"]);
    assert_eq!(LaunchDetail::LABELS, ["blocker cycle"]);
    assert_eq!(PrState::LABELS, ["merged", "closed", "open"]);
    assert_eq!(Track::LABELS, ["quick", "standard", "deep", "bug"]);
}

#[test]
fn ticket_note_spellings_are_frozen() {
    assert_eq!(
        Status::LABELS,
        [
            "todo",
            "queued",
            "in-progress",
            "in-review",
            "done",
            "blocked",
            "cancelled"
        ]
    );
    assert_eq!(
        Actor::LABELS,
        ["cli", "dispatcher", "sync", "human", "flow"]
    );
    assert_eq!(
        Priority::LABELS,
        ["Highest", "High", "Medium", "Low", "Lowest"]
    );
    assert_eq!(Source::LABELS, ["github", "local"]);
    assert_eq!(Phase::LABELS, ["dev", "to-test", "testing"]);
}
