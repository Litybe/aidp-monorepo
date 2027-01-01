use super::*;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_tickets::models::enums::pr_state::PrState;
use std::process::Output;

const OPEN_LIST: &[u8] = include_bytes!("../fixtures/ticket_adoption/gh_pr_list_open.json");
const MERGED_LIST: &[u8] = include_bytes!("../fixtures/ticket_adoption/gh_pr_list_merged.json");
const CLOSED_LIST: &[u8] = include_bytes!("../fixtures/ticket_adoption/gh_pr_list_closed.json");
const OPEN_VIEW: &str = include_str!("../fixtures/ticket_adoption/open_pr_view.json");
const CLOSED_VIEW: &str = include_str!("../fixtures/ticket_adoption/closed_pr_view.json");
const TICKET_KEY: &str = "SVC-1";
const FALLBACK_BRANCH: &str = "feat/SVC-1";
const OPEN_LIST_NUMBER: u64 = 61;

const FIX_BRANCH: &str = "fix/SVC-1";

/// Answers `gh pr view fix/SVC-1` only.
struct FixBranchGh;

impl ProcessRunner for FixBranchGh {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        if !spec.args.iter().any(|arg| arg == FIX_BRANCH) {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        Ok(Output {
            status: Default::default(),
            stdout: OPEN_VIEW.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }

    fn spawn(&self, _: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[test]
fn a_bug_fix_branch_pull_request_is_found_for_its_ticket() {
    let _installed = aidp_core::host_runner::install(std::sync::Arc::new(FixBranchGh));

    let candidate = find_for_ticket(Path::new("."), TICKET_KEY).unwrap();

    assert_eq!(candidate.adopted.branch, FIX_BRANCH);
}

/// An open pull request in a `gh pr list` payload is adoptable as open.
#[test]
fn open_list_classifies_as_open() {
    let candidate = pick_from_list(OPEN_LIST, FALLBACK_BRANCH).unwrap();

    assert_eq!(candidate.adopted.pr.state, Some(PrState::Open));
    assert_eq!(candidate.adopted.pr.number, Some(OPEN_LIST_NUMBER));
}

/// A merged pull request in a `gh pr list` payload is adoptable as merged.
#[test]
fn merged_list_classifies_as_merged() {
    let candidate = pick_from_list(MERGED_LIST, FALLBACK_BRANCH).unwrap();

    assert_eq!(candidate.adopted.pr.state, Some(PrState::Merged));
}

/// A closed unmerged pull request is never adopted.
#[test]
fn closed_list_yields_no_candidate() {
    assert!(pick_from_list(CLOSED_LIST, FALLBACK_BRANCH).is_none());
}

/// The fallback branch stands in when `gh` reports no head branch.
#[test]
fn missing_head_branch_falls_back_to_the_feature_branch() {
    let view: GhPrView = serde_json::from_str(OPEN_VIEW).unwrap();

    match classify_view(&view, &feature_branch_of(TICKET_KEY)) {
        PrClassification::Adoptable(candidate) => {
            assert_eq!(candidate.adopted.branch, FALLBACK_BRANCH);
            assert!(candidate.is_draft);
        }
        PrClassification::ClosedUnmerged => panic!("an open pull request is adoptable"),
    }
}

/// A `gh pr view` value of a closed pull request has no candidate.
#[test]
fn closed_view_value_yields_no_candidate() {
    let value: Value = serde_json::from_str(CLOSED_VIEW).unwrap();

    assert!(candidate_from_value(&value, FALLBACK_BRANCH).is_none());
}

/// A reference starting with a dash is never handed to `gh`.
#[test]
fn dash_reference_is_refused() {
    assert!(view_pr(std::path::Path::new("."), "--web").is_none());
    assert!(view_args("--web").is_none());
    assert!(view_args(" -R").is_none());
    assert_eq!(view_args("42").unwrap()[2], "42");
}
