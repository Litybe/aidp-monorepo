//! Tests for the local parent and blocker links.

use super::*;
use crate::model::Source;
use crate::store::TicketStore;

#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

use test_support::{github_meta, ticket};

const FIRST: &str = "LOC-1";
const SECOND: &str = "LOC-2";
const THIRD: &str = "LOC-3";
const MIRROR: &str = "GH-5";

/// A local ticket with the given links.
fn linked(key: &str, parent: Option<&str>, blocked_by: &[&str]) -> Ticket {
    let mut built = ticket(key, Source::Local);
    built.autopilot.links = TicketLinks {
        parent: parent.map(str::to_string),
        blocked_by: blocked_by
            .iter()
            .map(|blocker| blocker.to_string())
            .collect(),
    };
    built
}

fn links(parent: Option<&str>, blocked_by: &[&str]) -> TicketLinks {
    linked("x", parent, blocked_by).autopilot.links
}

fn three() -> Vec<Ticket> {
    vec![
        linked(FIRST, None, &[]),
        linked(SECOND, None, &[FIRST]),
        linked(THIRD, None, &[]),
    ]
}

#[test]
fn self_link_is_refused() {
    assert_eq!(
        check(FIRST, &links(None, &[FIRST]), &three()),
        Err(LinksError::SelfLink)
    );
    assert_eq!(
        check(FIRST, &links(Some(FIRST), &[]), &three()),
        Err(LinksError::SelfLink)
    );
}

#[test]
fn unknown_target_is_refused() {
    assert_eq!(
        check(FIRST, &links(None, &["LOC-99"]), &three()),
        Err(LinksError::UnknownTicket("LOC-99".to_string()))
    );
}

#[test]
fn blocker_cycle_is_refused() {
    assert_eq!(
        check(FIRST, &links(None, &[SECOND]), &three()),
        Err(LinksError::Cycle)
    );
    assert_eq!(check(THIRD, &links(None, &[SECOND]), &three()), Ok(()));
}

#[test]
fn parent_cycle_is_refused() {
    let tickets = vec![
        linked(FIRST, None, &[]),
        linked(SECOND, Some(FIRST), &[]),
        linked(THIRD, Some(SECOND), &[]),
    ];
    assert_eq!(
        check(FIRST, &links(Some(THIRD), &[]), &tickets),
        Err(LinksError::Cycle)
    );
    assert_eq!(check(THIRD, &links(Some(FIRST), &[]), &tickets), Ok(()));
}

#[test]
fn the_parent_of_a_mirror_keeps_its_repository_key_prefix() {
    let mut mirror = ticket("PH-5", Source::Github);
    let mut meta = github_meta(5, Vec::new());
    meta.parent = Some(2);
    mirror.github = Some(meta);

    assert_eq!(parent_of(&mirror).as_deref(), Some("PH-2"));
}

#[test]
fn github_parent_and_blockers_are_read() {
    let mut mirror = ticket("GH-5", Source::Github);
    let mut meta = github_meta(5, Vec::new());
    meta.parent = Some(2);
    mirror.github = Some(meta);
    assert_eq!(parent_of(&mirror).as_deref(), Some("GH-2"));
    let statuses = HashMap::from([(FIRST.to_string(), Status::Done)]);
    mirror.autopilot.links.blocked_by = vec![FIRST.to_string(), "GH-404".to_string()];
    let found = blockers_of(&mirror, &statuses);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].state, IssueState::Closed);
}

#[test]
fn github_blocker_closes_a_mixed_cycle() {
    let mut mirror = ticket(MIRROR, Source::Github);
    let blocker = BlockerLink {
        key: FIRST.to_string(),
        state: IssueState::Open,
    };
    mirror.github = Some(github_meta(5, vec![blocker]));
    let tickets = vec![linked(FIRST, None, &[]), mirror];
    assert_eq!(
        check(FIRST, &links(None, &[MIRROR]), &tickets),
        Err(LinksError::Cycle)
    );
    assert_eq!(check(FIRST, &links(None, &[]), &tickets), Ok(()));
}

#[test]
fn children_are_the_tickets_naming_the_parent() {
    let tickets = vec![
        linked(FIRST, None, &[]),
        linked(SECOND, Some(FIRST), &[]),
        linked(THIRD, None, &[]),
    ];
    let children = children_of(FIRST, &tickets);
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].key, SECOND);
}

#[test]
fn set_stores_deduplicated_links_and_refuses_unknown_ticket() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("links-set");
    let store = TicketStore::open(workspace.path()).unwrap();
    for built in three() {
        test_support::seed(&store, &built);
    }
    let stored = set(&store, THIRD, links(Some(FIRST), &[SECOND, SECOND])).unwrap();
    assert_eq!(stored.autopilot.links.blocked_by, vec![SECOND.to_string()]);
    let (reread, _, _) = store.get(THIRD).unwrap();
    assert_eq!(reread.autopilot.links.parent.as_deref(), Some(FIRST));
    assert!(set(&store, "LOC-99", links(None, &[])).is_err());
    assert!(set(&store, FIRST, links(None, &[THIRD])).is_err());
}

#[test]
fn the_store_finds_children_by_their_local_or_github_parent() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("links-children");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut mirror = ticket("GH-6", Source::Github);
    let mut meta = github_meta(6, Vec::new());
    meta.parent = Some(5);
    mirror.github = Some(meta);
    let mut moved = ticket("GH-7", Source::Github);
    let mut meta = github_meta(7, Vec::new());
    meta.parent = Some(5);
    moved.github = Some(meta);
    moved.autopilot.links.parent = Some(FIRST.to_string());
    for built in [
        mirror,
        moved,
        linked(SECOND, Some(FIRST), &[]),
        linked(THIRD, None, &[]),
    ] {
        test_support::seed(&store, &built);
    }
    let keys = |parent: &str| {
        let mut keys: Vec<String> = store
            .children_of(parent)
            .unwrap()
            .into_iter()
            .map(|child| child.key)
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(MIRROR), ["GH-6"]);
    assert_eq!(keys(FIRST), ["GH-7", SECOND]);
    assert!(keys("LOC-5").is_empty(), "GH-6 is the child of GH-5 only");
}
