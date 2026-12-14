//! Rewind of a session worktree on a real temporary git repository.

use aidp_gateway::models::constants::session_checkpoints::{SAFETY_LABEL, SAFETY_TURN};
use aidp_gateway::session_checkpoints::{
    create_checkpoint, is_valid_sha, list_checkpoints, restore_worktree,
};
use std::path::Path;
use std::process::Command;

const SESSION: &str = "sess-1";
const TRACKED: &str = "a.txt";
const KEPT_UNTRACKED: &str = "keep.txt";
const ADDED_TRACKED: &str = "new.txt";
const STRAY: &str = "stray.txt";
const IGNORED: &str = "ignored.log";
const IGNORE_RULES: &str = "*.log\n";
const GITIGNORE: &str = ".gitignore";
const AT_CHECKPOINT: &str = "v1\n";
const LATER: &str = "v2\n";
const CHECKPOINT_TURN: u32 = 1;
const CHECKPOINT_LABEL: &str = "start";

fn git_in(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn write(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).expect("write file");
}

#[test]
fn restore_makes_worktree_and_index_equal_to_checkpoint_and_keeps_a_safety_copy() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir = temp.path();
    git_in(dir, &["init", "-q"]);
    write(dir, GITIGNORE, IGNORE_RULES);
    write(dir, TRACKED, "base\n");
    git_in(dir, &["add", "-A"]);
    git_in(dir, &["commit", "-q", "-m", "init"]);
    write(dir, TRACKED, AT_CHECKPOINT);
    write(dir, KEPT_UNTRACKED, AT_CHECKPOINT);
    let checkpoint =
        create_checkpoint(dir, SESSION, CHECKPOINT_TURN, CHECKPOINT_LABEL).expect("checkpoint");

    write(dir, TRACKED, LATER);
    std::fs::remove_file(dir.join(KEPT_UNTRACKED)).expect("remove");
    write(dir, ADDED_TRACKED, LATER);
    git_in(dir, &["add", ADDED_TRACKED]);
    write(dir, STRAY, LATER);
    write(dir, IGNORED, LATER);
    create_checkpoint(dir, SESSION, SAFETY_TURN, SAFETY_LABEL).expect("safety");

    restore_worktree(dir, &checkpoint.sha).expect("restore");

    assert_eq!(
        std::fs::read_to_string(dir.join(TRACKED)).unwrap().trim(),
        AT_CHECKPOINT.trim()
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(KEPT_UNTRACKED))
            .unwrap()
            .trim(),
        AT_CHECKPOINT.trim()
    );
    assert!(!dir.join(ADDED_TRACKED).exists());
    assert!(!dir.join(STRAY).exists());
    assert!(dir.join(IGNORED).exists());
    git_in(dir, &["diff", "--cached", "--quiet", &checkpoint.sha]);
    let safety = list_checkpoints(dir, SESSION)
        .into_iter()
        .find(|item| item.turn == SAFETY_TURN)
        .expect("safety checkpoint listed");
    let saved = git_in(dir, &["ls-tree", "-r", "--name-only", &safety.sha]);
    assert!(saved.lines().any(|line| line == STRAY));
}

#[test]
fn sha_validation_accepts_only_hex_of_sane_length() {
    assert!(!is_valid_sha("--help"));
    assert!(!is_valid_sha("abc"));
    assert!(is_valid_sha("0123abcdef"));
}
