use super::*;
use aidp_gateway_base::models::constants::session_checkpoints::{
    BLOCKED_LIVE_SESSION, BLOCKED_MAIN_WORKTREE, BLOCKED_NOT_GIT,
};

#[test]
fn checkpoint_ref_sanitizes_session_id() {
    assert_eq!(
        checkpoint_ref("sess-123/abc", 2),
        "refs/aidp/checkpoints/sess-123_abc/2"
    );
}

#[test]
fn checkpoint_ref_never_contains_dots_or_separators() {
    assert_eq!(checkpoint_ref("..", 1), "refs/aidp/checkpoints/__/1");
    assert_eq!(checkpoint_ref("", 1), "refs/aidp/checkpoints/_/1");
}

#[test]
fn parse_checkpoints_orders_by_turn_and_strips_prefix() {
    let raw = "refs/aidp/checkpoints/s1/2\taaa111\t2026-12-13T10:00:00Z\taidp checkpoint 2: Fix bug\nrefs/aidp/checkpoints/s1/1\tbbb222\t2026-12-13T09:00:00Z\taidp checkpoint 1: Initial\n";
    let list = parse_checkpoints(raw);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].turn, 1);
    assert_eq!(list[0].sha, "bbb222");
    assert_eq!(list[0].label, "Initial");
    assert_eq!(list[1].turn, 2);
    assert_eq!(list[1].label, "Fix bug");
}

fn state(in_git_repo: bool, is_worktree: bool, is_live: bool) -> RewindState {
    RewindState {
        in_git_repo,
        is_worktree,
        is_live,
    }
}

#[test]
fn rewind_guard_blocks_main_checkout_and_live_session() {
    assert_eq!(
        rewind_guard(state(false, false, false)),
        Err(BLOCKED_NOT_GIT)
    );
    assert_eq!(
        rewind_guard(state(true, false, false)),
        Err(BLOCKED_MAIN_WORKTREE)
    );
    assert_eq!(
        rewind_guard(state(true, true, true)),
        Err(BLOCKED_LIVE_SESSION)
    );
    assert_eq!(rewind_guard(state(true, true, false)), Ok(()));
}
