use super::choices::Choices;
use aidp_core::models::enums::diff_side::DiffSide;
use aidp_integrations::models::enums::bots_filter::BotsFilter;
use aidp_integrations::models::enums::review_event::ReviewEvent;

/// `--bots`.
pub const BOTS: Choices<BotsFilter> = Choices::exact(&[
    (
        "hide",
        "Leave bot-authored pull requests out",
        BotsFilter::Hide,
    ),
    (
        "show",
        "List bot-authored pull requests with the others",
        BotsFilter::Show,
    ),
    (
        "only",
        "List only bot-authored pull requests",
        BotsFilter::Only,
    ),
]);

/// `--side` and `--start-side`.
pub const DIFF_SIDE: Choices<DiffSide> = Choices::exact(&[
    ("LEFT", "The removed lines", DiffSide::Left),
    ("RIGHT", "The added and unchanged lines", DiffSide::Right),
]);

/// `--event`.
pub const REVIEW_EVENT: Choices<ReviewEvent> = Choices::exact(&[
    ("APPROVE", "Approve the changes", ReviewEvent::Approve),
    (
        "REQUEST_CHANGES",
        "Block the merge until the changes are made",
        ReviewEvent::RequestChanges,
    ),
    (
        "COMMENT",
        "Leave remarks without a verdict",
        ReviewEvent::Comment,
    ),
]);

const _: () = assert!(BOTS.listed.len() == BotsFilter::ALL.len());
const _: () = assert!(DIFF_SIDE.listed.len() == DiffSide::ALL.len());
const _: () = assert!(REVIEW_EVENT.listed.len() == ReviewEvent::ALL.len());

#[cfg(test)]
#[path = "../../tests/unit/gh_args_tests.rs"]
mod tests;
