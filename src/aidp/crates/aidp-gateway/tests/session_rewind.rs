//! Rewind of a session worktree on an in-memory git repository.

use aidp_gateway::models::constants::session_checkpoints::{SAFETY_LABEL, SAFETY_TURN};
use aidp_gateway::session_checkpoints::{
    create_checkpoint_on, is_valid_sha, list_checkpoints_on, restore_worktree_on,
};
use aidp_testkit::FakeGit;
use std::path::Path;

const SESSION: &str = "sess-1";
const TRACKED: &str = "a.txt";
const KEPT_UNTRACKED: &str = "keep.txt";
const ADDED_TRACKED: &str = "new.txt";
const STRAY: &str = "stray.txt";
const IGNORED: &str = "ignored.log";
const IGNORE_RULES: &str = "*.log
";
const GITIGNORE: &str = ".gitignore";
const AT_CHECKPOINT: &str = "v1
";
const LATER: &str = "v2
";
const CHECKPOINT_TURN: u32 = 1;
const CHECKPOINT_LABEL: &str = "start";

fn write(dir: &Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).expect("write file");
}

#[test]
fn restore_makes_worktree_and_index_equal_to_checkpoint_and_keeps_a_safety_copy() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir = temp.path();
    let git = FakeGit::new();
    git.seed(
        dir,
        None,
        "main",
        &[
            (GITIGNORE, IGNORE_RULES),
            (
                TRACKED, "base
",
            ),
        ],
    );
    write(dir, TRACKED, AT_CHECKPOINT);
    write(dir, KEPT_UNTRACKED, AT_CHECKPOINT);
    let checkpoint = create_checkpoint_on(&git, dir, SESSION, CHECKPOINT_TURN, CHECKPOINT_LABEL)
        .expect("checkpoint");

    write(dir, TRACKED, LATER);
    std::fs::remove_file(dir.join(KEPT_UNTRACKED)).expect("remove");
    write(dir, ADDED_TRACKED, LATER);
    git.run(dir, &["add", ADDED_TRACKED]).expect("git add");
    write(dir, STRAY, LATER);
    write(dir, IGNORED, LATER);
    create_checkpoint_on(&git, dir, SESSION, SAFETY_TURN, SAFETY_LABEL).expect("safety");

    restore_worktree_on(&git, dir, &checkpoint.sha).expect("restore");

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
    git.run(dir, &["diff", "--cached", "--quiet", &checkpoint.sha])
        .expect("index matches checkpoint");
    let safety = list_checkpoints_on(&git, dir, SESSION)
        .into_iter()
        .find(|item| item.turn == SAFETY_TURN)
        .expect("safety checkpoint listed");
    let saved = git
        .run(dir, &["ls-tree", "-r", "--name-only", &safety.sha])
        .expect("ls-tree");
    assert!(saved.lines().any(|line| line == STRAY));
}

#[test]
fn sha_validation_accepts_only_hex_of_sane_length() {
    assert!(!is_valid_sha("--help"));
    assert!(!is_valid_sha("abc"));
    assert!(is_valid_sha("0123abcdef"));
}
