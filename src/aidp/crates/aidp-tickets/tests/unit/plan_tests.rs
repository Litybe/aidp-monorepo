//! Tests for blocker-aware planning, flow routes and the skip reason wire forms.

use super::*;
use crate::config::DispatcherConfig;
use crate::model::{Autopilot, Source};
use crate::models::blocker_link::BlockerLink;
use crate::models::enums::issue_state::IssueState;

#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

use test_support::{github_meta, link, ticket};

const TEMPLATE: &str = "dev-x";
const BLOCKED_KEY: &str = "GH-2";
const BLOCKER_KEY: &str = "GH-1";
const DEMAND_INPUTS: [&str; 2] = ["issue", "prompt"];
const SLOTS: u32 = 5;

/// A GitHub mirror blocked by the given links, optionally started by hand.
fn blocked_ticket(key: &str, blocked_by: Vec<BlockerLink>, manual: bool) -> Ticket {
    let number = key.trim_start_matches("GH-").parse().unwrap_or(0);
    Ticket {
        template: Some(TEMPLATE.to_string()),
        github: Some(github_meta(number, blocked_by)),
        autopilot: Autopilot {
            manual_priority: manual.then_some(true),
            ..Default::default()
        },
        ..ticket(key, Source::Github)
    }
}

fn catalog() -> TemplateCatalog {
    let mut catalog = TemplateCatalog::empty();
    catalog.insert(
        TEMPLATE,
        DEMAND_INPUTS.iter().map(|name| name.to_string()).collect(),
    );
    catalog
}

/// Plans the candidates against an unconstrained budget.
fn run_plan(candidates: &[Ticket]) -> DispatchPlan {
    let cfg = DispatcherConfig {
        slots: SLOTS,
        ..Default::default()
    };
    plan(&PlanInputs {
        candidates,
        running: &[],
        budget: &BudgetGate::unconstrained(),
        templates: &catalog(),
        cfg: &cfg,
        worktree_holders: None,
        lanes: None,
    })
}

/// An open blocker skips the ticket, which stays to-do.
#[test]
fn open_blocker_skips_with_waiting_on_and_ticket_stays_todo() {
    let candidates = vec![blocked_ticket(
        BLOCKED_KEY,
        vec![link(BLOCKER_KEY, IssueState::Open)],
        false,
    )];
    let result = run_plan(&candidates);
    assert!(result.launches.is_empty());
    assert_eq!(
        result.skipped,
        vec![(
            BLOCKED_KEY.to_string(),
            PlanSkipReason::WaitingOn(vec![BLOCKER_KEY.to_string()])
        )]
    );
    assert_eq!(result.skipped[0].1.as_str(), "waiting-on:GH-1");
    assert_eq!(candidates[0].status, Status::Todo);
}

/// A closed blocker no longer blocks.
#[test]
fn closed_blocker_launches() {
    let result = run_plan(&[blocked_ticket(
        BLOCKED_KEY,
        vec![link(BLOCKER_KEY, IssueState::Closed)],
        false,
    )]);
    assert_eq!(result.launches.len(), 1);
}

/// Two tickets blocking each other still launch, flagged with the cycle detail.
#[test]
fn mutual_blockers_launch_with_blocker_cycle_detail() {
    let first = blocked_ticket(
        BLOCKER_KEY,
        vec![link(BLOCKED_KEY, IssueState::Open)],
        false,
    );
    let second = blocked_ticket(
        BLOCKED_KEY,
        vec![link(BLOCKER_KEY, IssueState::Open)],
        false,
    );
    let result = run_plan(&[first, second]);
    let launched = result
        .launches
        .iter()
        .find(|launch| launch.key == BLOCKER_KEY)
        .expect("first ticket launches");
    assert_eq!(launched.detail, Some(LaunchDetail::BlockerCycle));
}

/// A manually started ticket launches despite its blocker.
#[test]
fn blocked_ticket_with_manual_start_launches() {
    let result = run_plan(&[blocked_ticket(
        BLOCKED_KEY,
        vec![link(BLOCKER_KEY, IssueState::Open)],
        true,
    )]);
    assert_eq!(result.launches.len(), 1);
    assert!(result.launches[0].manual);
}

/// A GitHub mirror routed to an issue-mode template carries its issue number.
#[test]
fn github_mirror_launches_in_issue_mode() {
    let result = run_plan(&[blocked_ticket("GH-237", Vec::new(), false)]);
    assert_eq!(result.launches[0].demand, Demand::Issue { number: 237 });
    assert_eq!(result.launches[0].flow, None);
}

/// A ticket whose route names a flow launches that flow, with no template needed.
#[test]
fn flow_route_launches_without_template() {
    let mut routed = blocked_ticket("GH-12", Vec::new(), false);
    routed.template = None;
    routed.flow = Some("game-code".to_string());
    let launch = build_launch(&routed, &TemplateCatalog::empty()).expect("launches");
    assert_eq!(launch.flow.as_deref(), Some("game-code"));
    assert_eq!(launch.demand, Demand::Issue { number: 12 });
}

/// With `launch: flow`, a ticket naming no flow is skipped with the reason, never launched.
#[test]
fn flow_mode_skips_a_ticket_naming_no_flow() {
    let cfg = DispatcherConfig {
        slots: SLOTS,
        launch: DispatcherLaunch::Flow,
        ..Default::default()
    };
    let result = plan(&PlanInputs {
        candidates: &[blocked_ticket(BLOCKED_KEY, Vec::new(), false)],
        running: &[],
        budget: &BudgetGate::unconstrained(),
        templates: &catalog(),
        cfg: &cfg,
        worktree_holders: None,
        lanes: None,
    });
    assert!(result.launches.is_empty());
    assert_eq!(
        result.skipped,
        vec![(BLOCKED_KEY.to_string(), PlanSkipReason::NoFlow)]
    );
    assert_eq!(result.skipped[0].1.as_str(), SKIP_NO_FLOW);
}

/// The waiting-on wire form joins the blocker keys with commas.
#[test]
fn waiting_on_wire_form_joins_keys_with_commas() {
    let reason = PlanSkipReason::WaitingOn(vec!["A".to_string(), "B".to_string()]);
    assert_eq!(reason.as_str(), "waiting-on:A,B");
}

const LOCAL_KEY: &str = "LOC-2";
const LOCAL_BLOCKER: &str = "LOC-1";

/// A local ticket waiting on `blockers`.
fn local_ticket(blockers: &[&str]) -> Ticket {
    Ticket {
        template: Some(TEMPLATE.to_string()),
        autopilot: Autopilot {
            links: crate::models::ticket_links::TicketLinks {
                parent: None,
                blocked_by: blockers.iter().map(|key| key.to_string()).collect(),
            },
            ..Default::default()
        },
        ..ticket(LOCAL_KEY, Source::Local)
    }
}

/// Plans one local ticket against the given status of its blocker.
fn run_local(blockers: &[&str], statuses: &[(&str, Status)]) -> DispatchPlan {
    let cfg = DispatcherConfig {
        slots: SLOTS,
        ..Default::default()
    };
    plan(&PlanInputs {
        candidates: &[local_ticket(blockers)],
        running: &[],
        budget: &BudgetGate::unconstrained(),
        templates: &catalog(),
        cfg: &cfg,
        worktree_holders: None,
        lanes: Some(&LaneLoad {
            statuses: statuses
                .iter()
                .map(|(key, status)| (key.to_string(), *status))
                .collect(),
            ..LaneLoad::default()
        }),
    })
}

/// A local blocker that is not done holds the ticket back.
#[test]
fn local_blocker_in_progress_waits() {
    let result = run_local(&[LOCAL_BLOCKER], &[(LOCAL_BLOCKER, Status::InProgress)]);
    assert!(result.launches.is_empty());
    assert_eq!(result.skipped[0].1.as_str(), "waiting-on:LOC-1");
}

/// A done or cancelled local blocker releases the ticket.
#[test]
fn local_blocker_done_or_cancelled_launches() {
    for status in [Status::Done, Status::Cancelled] {
        let result = run_local(&[LOCAL_BLOCKER], &[(LOCAL_BLOCKER, status)]);
        assert_eq!(result.launches.len(), 1, "{status}");
    }
}

/// A blocker no ticket carries any more does not block.
#[test]
fn unknown_local_blocker_is_ignored() {
    assert_eq!(run_local(&[LOCAL_BLOCKER], &[]).launches.len(), 1);
}

/// Launches of the same pass count against the worktree cap.
#[test]
fn launches_of_one_pass_fill_the_worktree_cap() {
    let cfg = DispatcherConfig {
        slots: SLOTS,
        max_worktrees_per_project: 3,
        ..Default::default()
    };
    let candidates: Vec<Ticket> = ["GH-1", "GH-2", "GH-3"]
        .iter()
        .map(|key| {
            let mut routed = blocked_ticket(key, Vec::new(), false);
            routed.flow = Some("game-code".to_string());
            routed
        })
        .collect();
    let service = candidates[0].service.clone();
    let holders = HashMap::from([(service, vec!["GH-8".to_string(), "GH-9".to_string()])]);
    let result = plan(&PlanInputs {
        candidates: &candidates,
        running: &[],
        budget: &BudgetGate::unconstrained(),
        templates: &catalog(),
        cfg: &cfg,
        worktree_holders: Some(&holders),
        lanes: None,
    });
    assert_eq!(result.launches.len(), 1);
    let full = PlanSkipReason::WorktreeCap(vec![
        "GH-8".to_string(),
        "GH-9".to_string(),
        result.launches[0].key.clone(),
    ]);
    assert_eq!(result.skipped.len(), 2);
    assert!(result.skipped.iter().all(|(_, reason)| *reason == full));
}
