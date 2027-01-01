use super::choices::Choices;
use aidp_tickets::model::{IssueType, Priority, Source, Status};
use aidp_tickets::models::track::Track;

/// `--status` and the STATUS argument.
pub const STATUS: Choices<Status> = Choices {
    listed: &[
        ("todo", "Waiting to be picked up", Status::Todo),
        (
            "queued",
            "Selected by the dispatcher, not started yet",
            Status::Queued,
        ),
        (
            "in-progress",
            "A session is working on it",
            Status::InProgress,
        ),
        (
            "in-review",
            "A pull request awaits review",
            Status::InReview,
        ),
        ("done", "Finished", Status::Done),
        (
            "blocked",
            "Stuck until a human or an event unblocks it",
            Status::Blocked,
        ),
        ("cancelled", "Abandoned", Status::Cancelled),
    ],
    spelling: |typed| typed.parse().ok(),
};

/// `--priority`; `P1`..`P5` and `1`..`5` are read too.
pub const PRIORITY: Choices<Priority> = Choices {
    listed: &[
        ("highest", "Most urgent (`P1`, `1`)", Priority::Highest),
        ("high", "Urgent (`P2`, `2`)", Priority::High),
        ("medium", "Default urgency (`P3`, `3`)", Priority::Medium),
        ("low", "Not urgent (`P4`, `4`)", Priority::Low),
        ("lowest", "Least urgent (`P5`, `5`)", Priority::Lowest),
    ],
    spelling: |typed| typed.parse().ok(),
};

/// `--source`.
pub const SOURCE: Choices<Source> = Choices {
    listed: &[
        ("github", "Mirrored from a GitHub issue", Source::Github),
        ("local", "Authored locally", Source::Local),
    ],
    spelling: |typed| typed.parse().ok(),
};

/// `--type`.
pub const ISSUE_TYPE: Choices<IssueType> = Choices {
    listed: &[
        ("story", "A user-facing capability", IssueType::Story),
        ("task", "A unit of work", IssueType::Task),
        ("bug", "A defect", IssueType::Bug),
        ("spike", "A time-boxed investigation", IssueType::Spike),
    ],
    spelling: |typed| typed.parse().ok(),
};

/// `--track`.
pub const TRACK: Choices<Track> = Choices {
    listed: &[
        ("quick", "Skips the study and the plan gate", Track::Quick),
        ("standard", "Runs the study and the plan", Track::Standard),
        ("deep", "Also gates the plan for human review", Track::Deep),
        (
            "bug",
            "Writes the failing test that reproduces the bug first",
            Track::Bug,
        ),
    ],
    spelling: |typed| typed.parse().ok(),
};

const _: () = assert!(STATUS.listed.len() == Status::ALL.len());
const _: () = assert!(PRIORITY.listed.len() == Priority::ALL.len());
const _: () = assert!(SOURCE.listed.len() == Source::ALL.len());
const _: () = assert!(ISSUE_TYPE.listed.len() == IssueType::ALL.len());
const _: () = assert!(TRACK.listed.len() == Track::ALL.len());

#[cfg(test)]
#[path = "../../tests/unit/ticket_args_tests.rs"]
mod tests;
