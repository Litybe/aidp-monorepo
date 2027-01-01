//! The PR worktree on real repositories: created or refreshed from `origin`, and released only
//! when nothing in it would be lost.

use std::path::{Path, PathBuf};

use aidp_gateway_sessions::worktrees::{
    ensure_pr_worktree, release_pr_worktree, remove_pr_worktree, EnsureError,
};
use aidp_testkit::{fake_git::FakeGit, temp_workspace::TempWorkspace};

const BRANCH: &str = "feat/GH-7";
const MAIN_BRANCH: &str = "main";
const REPO: &str = "game";
const NUMBER: u64 = 7;
const SEED_FILE: &str = "README.md";
const PUSHED_FILE: &str = "pushed.txt";
const LOCAL_FILE: &str = "local.txt";
struct World {
    root: TempWorkspace,
    git: FakeGit,
    project: PathBuf,
    vault: PathBuf,
}

/// A project whose `BRANCH` exists on origin only, with one commit past `main`.
fn world(tag: &str) -> World {
    let root = TempWorkspace::new(tag);
    let project = root.child("project");
    let vault = root.child("vault");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&vault).unwrap();
    let git = FakeGit::new();
    git.seed(
        &project,
        Some(&root.child("origin.git")),
        MAIN_BRANCH,
        &[(SEED_FILE, "game")],
    );
    git.run(&project, &["checkout", "-b", BRANCH]).unwrap();
    std::fs::write(project.join(PUSHED_FILE), PUSHED_FILE).unwrap();
    git.run(&project, &["add", "."]).unwrap();
    git.run(&project, &["commit", "-m", PUSHED_FILE]).unwrap();
    git.run(&project, &["push", "origin", BRANCH]).unwrap();
    git.run(&project, &["checkout", MAIN_BRANCH]).unwrap();
    git.run(&project, &["branch", "-D", BRANCH]).unwrap();
    World {
        root,
        git,
        project,
        vault,
    }
}

impl World {
    fn run(&self, directory: &Path, args: &[&str]) -> String {
        self.git.run(directory, args).unwrap()
    }

    fn ensure(&self) -> Result<PathBuf, EnsureError> {
        ensure_pr_worktree(&self.git, &self.project, &self.vault, REPO, NUMBER, BRANCH)
            .map(|ensured| ensured.workspace.path)
    }

    fn release(&self) -> Result<(), String> {
        release_pr_worktree(
            &self.git,
            &self.project,
            &self.vault,
            REPO,
            &[BRANCH.to_string()],
            &|_| None,
        )
    }

    fn origin_head(&self) -> String {
        self.run(&self.project, &["rev-parse", &format!("origin/{BRANCH}")])
    }

    fn head(&self, directory: &Path) -> String {
        self.run(directory, &["rev-parse", "HEAD"])
    }

    fn head_name(&self, directory: &Path) -> String {
        self.run(directory, &["rev-parse", "--abbrev-ref", "HEAD"])
    }
}

#[test]
fn a_branch_only_on_origin_is_checked_out_from_origin() {
    let world = world("pr-from-origin");

    let path = world.ensure().unwrap();

    assert_eq!(world.head_name(&path), BRANCH);
    assert_eq!(world.head(&path), world.origin_head());
    assert!(path.join(PUSHED_FILE).is_file());
}

#[test]
fn a_local_branch_behind_origin_is_fast_forwarded() {
    let world = world("pr-behind");
    world.run(&world.project, &["branch", BRANCH, MAIN_BRANCH]);

    let path = world.ensure().unwrap();

    assert_eq!(world.head(&path), world.origin_head());
}

#[test]
fn a_clean_detached_worktree_is_put_back_on_the_branch_and_advanced() {
    let world = world("pr-detached");
    let path = world.ensure().unwrap();
    world.run(&path, &["checkout", "--detach"]);
    world.run(&path, &["branch", "-f", BRANCH, MAIN_BRANCH]);

    world.ensure().unwrap();

    assert_eq!(world.head_name(&path), BRANCH);
    assert_eq!(world.head(&path), world.origin_head());
}

#[test]
fn a_modified_worktree_is_reused_untouched() {
    let world = world("pr-modified");
    let path = world.ensure().unwrap();
    world.run(&path, &["checkout", "--detach"]);
    std::fs::write(path.join(LOCAL_FILE), LOCAL_FILE).unwrap();

    world.ensure().unwrap();

    assert_eq!(world.head_name(&path), "HEAD");
    assert!(path.join(LOCAL_FILE).is_file());
}

#[test]
fn a_released_worktree_whose_branch_is_taken_is_refused_with_the_holder() {
    let world = world("pr-held");
    let path = world.ensure().unwrap();
    world.release().unwrap();
    world.run(&world.project, &["checkout", BRANCH]);

    let refused = world.ensure().unwrap_err();

    assert!(matches!(
        refused,
        EnsureError::BranchCheckedOutElsewhere { .. }
    ));
    assert_eq!(world.head_name(&path), "HEAD");
}

#[test]
fn releasing_leaves_every_other_holder_on_its_branch() {
    let world = world("pr-other-holder");
    let lane = world.root.child("lane");
    world.run(&world.project, &["fetch", "origin"]);
    world.run(
        &world.project,
        &["worktree", "add", lane.to_str().unwrap(), BRANCH],
    );

    world.release().unwrap();

    assert_eq!(world.head_name(&lane), BRANCH);
}

#[test]
fn a_worktree_someone_works_in_is_not_released() {
    let world = world("pr-held");
    let path = world.ensure().unwrap();

    let error = release_pr_worktree(
        &world.git,
        &world.project,
        &world.vault,
        REPO,
        &[BRANCH.to_string()],
        &|_| Some("session s1".to_string()),
    )
    .unwrap_err();

    assert!(error.contains("in use by session s1"), "{error}");
    assert_eq!(world.head_name(&path), BRANCH);
}

#[test]
fn a_released_worktree_with_everything_pushed_is_removed() {
    let world = world("pr-released-removed");
    let path = world.ensure().unwrap();
    world.release().unwrap();

    remove_pr_worktree(&world.git, &|_| {}, &world.project, &path, BRANCH, &[]).unwrap();

    assert!(!path.exists());
}
