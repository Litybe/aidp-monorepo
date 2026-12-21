//! The PR worktree on real repositories: created or refreshed from `origin`, and released only
//! when nothing in it would be lost.

use std::path::{Path, PathBuf};

use aidp_core::process_runner::OsProcessRunner;
use aidp_gateway::worktrees::{ensure_pr_worktree, release_pr_worktree, EnsureError};
use aidp_testkit::{GitFixture, TempWorkspace};

const BRANCH: &str = "feat/GH-7";
const MAIN_BRANCH: &str = "main";
const REPO: &str = "game";
const NUMBER: u64 = 7;
const SEED_FILE: &str = "README.md";
const PUSHED_FILE: &str = "pushed.txt";
const LOCAL_FILE: &str = "local.txt";
const FIXTURE: GitFixture<'static> = GitFixture {
    files: &[(SEED_FILE, "game")],
    empty_directories: &[],
    branch: Some(MAIN_BRANCH),
    user_name: "game",
    user_email: "game@example.test",
    autocrlf_off: true,
};

struct World {
    root: TempWorkspace,
    project: PathBuf,
    vault: PathBuf,
}

fn git(directory: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn commit(directory: &Path, file: &str) {
    std::fs::write(directory.join(file), file).unwrap();
    git(directory, &["add", "."]);
    git(directory, &["commit", "-m", file]);
}

/// A project whose `BRANCH` exists on origin only, with one commit past `main`.
fn world(tag: &str) -> World {
    let root = TempWorkspace::new(tag);
    let project = root.child("project");
    let vault = root.child("vault");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&vault).unwrap();
    FIXTURE.copy_with_origin_into(&project, &root.child("origin.git"));
    git(&project, &["checkout", "-b", BRANCH]);
    commit(&project, PUSHED_FILE);
    git(&project, &["push", "origin", BRANCH]);
    git(&project, &["checkout", MAIN_BRANCH]);
    git(&project, &["branch", "-D", BRANCH]);
    World {
        root,
        project,
        vault,
    }
}

impl World {
    fn ensure(&self) -> Result<PathBuf, EnsureError> {
        ensure_pr_worktree(
            &OsProcessRunner,
            &self.project,
            &self.vault,
            REPO,
            NUMBER,
            BRANCH,
        )
        .map(|ensured| ensured.workspace.path)
    }

    fn release(&self) -> Result<(), String> {
        release_pr_worktree(
            &OsProcessRunner,
            &self.project,
            &self.vault,
            REPO,
            &[BRANCH.to_string()],
        )
    }

    fn origin_head(&self) -> String {
        git(&self.project, &["rev-parse", &format!("origin/{BRANCH}")])
    }
}

fn head(directory: &Path) -> String {
    git(directory, &["rev-parse", "HEAD"])
}

fn head_name(directory: &Path) -> String {
    git(directory, &["rev-parse", "--abbrev-ref", "HEAD"])
}

#[test]
fn a_branch_only_on_origin_is_checked_out_from_origin() {
    let world = world("pr-from-origin");

    let path = world.ensure().unwrap();

    assert_eq!(head_name(&path), BRANCH);
    assert_eq!(head(&path), world.origin_head());
    assert!(path.join(PUSHED_FILE).is_file());
}

#[test]
fn a_local_branch_behind_origin_is_fast_forwarded() {
    let world = world("pr-behind");
    git(&world.project, &["branch", BRANCH, MAIN_BRANCH]);

    let path = world.ensure().unwrap();

    assert_eq!(head(&path), world.origin_head());
}

#[test]
fn a_clean_detached_worktree_is_put_back_on_the_branch_and_advanced() {
    let world = world("pr-detached");
    let path = world.ensure().unwrap();
    git(&path, &["checkout", "--detach"]);
    git(&path, &["branch", "-f", BRANCH, MAIN_BRANCH]);

    world.ensure().unwrap();

    assert_eq!(head_name(&path), BRANCH);
    assert_eq!(head(&path), world.origin_head());
}

#[test]
fn a_modified_worktree_is_reused_untouched() {
    let world = world("pr-modified");
    let path = world.ensure().unwrap();
    git(&path, &["checkout", "--detach"]);
    std::fs::write(path.join(LOCAL_FILE), LOCAL_FILE).unwrap();

    world.ensure().unwrap();

    assert_eq!(head_name(&path), "HEAD");
    assert!(path.join(LOCAL_FILE).is_file());
}

#[test]
fn a_released_worktree_whose_branch_is_taken_is_refused_with_the_holder() {
    let world = world("pr-held");
    let path = world.ensure().unwrap();
    world.release().unwrap();
    git(&world.project, &["checkout", BRANCH]);

    let refused = world.ensure().unwrap_err();

    assert!(matches!(
        refused,
        EnsureError::BranchCheckedOutElsewhere { .. }
    ));
    assert_eq!(head_name(&path), "HEAD");
}

#[test]
fn releasing_leaves_every_other_holder_on_its_branch() {
    let world = world("pr-other-holder");
    let lane = world.root.child("lane");
    git(&world.project, &["fetch", "origin"]);
    git(
        &world.project,
        &["worktree", "add", lane.to_str().unwrap(), BRANCH],
    );

    world.release().unwrap();

    assert_eq!(head_name(&lane), BRANCH);
}
