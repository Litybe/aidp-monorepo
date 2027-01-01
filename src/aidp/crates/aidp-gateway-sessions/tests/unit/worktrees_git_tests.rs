use std::path::{Path, PathBuf};
use std::time::Duration;

use aidp_testkit::FakeGit;

use crate::models::worktree_create_request::WorktreeCreateRequest;
use crate::worktrees::{
    create_branch_worktree, ensure, ensure_pr_worktree, ensure_scratch, existing_for_branch,
    list_branches, modified_count, release_branch_worktree, release_scratch, remove,
    remove_with_merged_oid, sweep_merged_branches, RemoveError, WIP_REF_PREFIX,
};

const KEY: &str = "LOC-1";
const REPO: &str = "repo";
const SCRATCH: &str = "idea";

struct Fixture {
    _root: tempfile::TempDir,
    git: FakeGit,
    project: PathBuf,
    vault: PathBuf,
}

impl Fixture {
    fn run_git(&self, dir: &Path, args: &[&str]) -> String {
        self.git.run(dir, args).unwrap()
    }
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let origin = root.path().join("origin.git");
    let project = root.path().join("project");
    let vault = root.path().join("vault");
    for dir in [&origin, &project, &vault] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let git = FakeGit::new();
    git.seed(&project, Some(&origin), "master", &[("a.txt", "a")]);
    Fixture {
        _root: root,
        git,
        project,
        vault,
    }
}

fn no_sleep(_: Duration) {}

fn no_merged(_: &str) -> Option<String> {
    None
}

/// Pushes `file` to `branch` of the origin from another clone: the project does not know it yet.
fn advance_origin(fx: &Fixture, branch: &str, file: &str) {
    let other = fx._root.path().join(format!("other-{branch}"));
    std::fs::create_dir_all(&other).unwrap();
    fx.git.seed(&other, None, branch, &[("a.txt", "a")]);
    let origin = fx._root.path().join("origin.git");
    fx.run_git(
        &other,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    std::fs::write(other.join(file), file).unwrap();
    fx.run_git(&other, &["add", "."]);
    fx.run_git(&other, &["commit", "-m", "advance"]);
    fx.run_git(&other, &["push", "-f", "origin", branch]);
}

fn branch_worktree(fx: &Fixture, branch: &str, base: Option<&str>) -> PathBuf {
    let request = WorktreeCreateRequest {
        path: fx.project.to_string_lossy().to_string(),
        branch: branch.to_string(),
        base: base.map(str::to_string),
        pr: None,
    };
    PathBuf::from(
        create_branch_worktree(&fx.git, &request, None)
            .unwrap()
            .path,
    )
}

#[test]
fn it_a_new_branch_starts_from_the_default_branch_of_origin_as_it_is_now() {
    let fx = fixture();
    fx.run_git(&fx.project, &["checkout", "-b", "work"]);
    advance_origin(&fx, "master", "b.txt");
    assert!(branch_worktree(&fx, "feat/new", None)
        .join("b.txt")
        .exists());
    assert!(!branch_worktree(&fx, "feat/old", Some("work"))
        .join("b.txt")
        .exists());
}

#[test]
fn it_a_new_branch_starts_from_the_local_default_branch_when_origin_does_not_answer() {
    let fx = fixture();
    std::fs::write(fx.project.join("local.txt"), "local").unwrap();
    fx.run_git(&fx.project, &["add", "."]);
    fx.run_git(&fx.project, &["commit", "-m", "local"]);
    let gone = fx._root.path().join("gone.git");
    fx.run_git(
        &fx.project,
        &["remote", "set-url", "origin", gone.to_str().unwrap()],
    );
    assert!(branch_worktree(&fx, "feat/new", None)
        .join("local.txt")
        .exists());
}

#[test]
fn it_a_branch_only_origin_has_is_listed_and_taken_up() {
    let fx = fixture();
    advance_origin(&fx, "topic", "topic.txt");
    assert!(branch_worktree(&fx, "topic", None)
        .join("topic.txt")
        .exists());
    advance_origin(&fx, "other", "other.txt");
    fx.run_git(&fx.project, &["fetch", "origin"]);
    let listing = list_branches(&fx.git, &fx.project);
    assert_eq!(listing.remote_branches, ["other"]);
    assert_eq!(listing.default_branch.as_deref(), Some("master"));
}

#[test]
fn it_first_launch_creates_then_relaunch_reuses() {
    let fx = fixture();
    let first = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    assert!(!first.reused);
    assert!(first.workspace.path.join("a.txt").is_file());
    assert_eq!(
        fx.run_git(&first.workspace.path, &["branch", "--show-current"]),
        "feat/LOC-1"
    );
    let second = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    assert!(second.reused);
    let found = existing_for_branch(&fx.git, &fx.project, &fx.vault, REPO, "feat/LOC-1");
    assert!(found.is_some());
}

#[test]
fn it_branch_checked_out_in_the_project_is_refused() {
    let fx = fixture();
    fx.run_git(&fx.project, &["checkout", "-b", "feat/LOC-1"]);
    let error = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap_err();
    assert_eq!(error.slug(), "branch-checked-out-elsewhere");
}

#[test]
fn it_local_ignored_files_are_copied_but_tracked_ones_are_not() {
    let fx = fixture();
    std::fs::create_dir_all(fx.project.join(".claude")).unwrap();
    std::fs::write(fx.project.join(".claude/settings.local.json"), "{}").unwrap();
    std::fs::write(fx.project.join(".env"), "SECRET=1").unwrap();
    let copy = vec![
        ".claude/settings.local.json".to_string(),
        "a.txt".to_string(),
    ];
    let ensured = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &copy).unwrap();
    assert!(ensured
        .workspace
        .path
        .join(".claude/settings.local.json")
        .is_file());
    assert!(!ensured.workspace.path.join(".env").exists());
}

#[test]
fn it_modified_worktree_is_refused_and_kept() {
    let fx = fixture();
    let ensured = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    let path = ensured.workspace.path;
    std::fs::write(path.join("a.txt"), "changed").unwrap();
    std::fs::write(path.join("new.txt"), "new").unwrap();
    assert_eq!(modified_count(&fx.git, &path), 2);
    let error = remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap_err();
    assert!(matches!(error, RemoveError::Dirty { .. }));
    assert!(path.exists());
    assert!(fx
        .run_git(&fx.project, &["for-each-ref", WIP_REF_PREFIX])
        .is_empty());
    assert!(!fx
        .run_git(&fx.project, &["branch", "--list", "feat/LOC-1"])
        .is_empty());
}

#[test]
fn it_clean_worktree_is_removed_without_a_wip_ref() {
    let fx = fixture();
    let ensured = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    let removed = remove(
        &fx.git,
        &no_sleep,
        &fx.project,
        &ensured.workspace.path,
        KEY,
        &claude_dirs(),
    )
    .unwrap();
    assert!(removed.salvaged_ref.is_none());
    assert!(fx
        .run_git(&fx.project, &["for-each-ref", WIP_REF_PREFIX])
        .is_empty());
}

#[test]
fn it_nested_isolation_worktree_works_from_a_linked_worktree() {
    let fx = fixture();
    let ensured = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    let path = ensured.workspace.path;
    let nested = path.join(".claude/worktrees/x");
    std::fs::create_dir_all(path.join(".claude/worktrees")).unwrap();
    fx.run_git(
        &path,
        &["worktree", "add", "-b", "iso-x", nested.to_str().unwrap()],
    );
    assert!(nested.join("a.txt").is_file());
    fx.run_git(
        &path,
        &["worktree", "remove", "--force", nested.to_str().unwrap()],
    );
}

#[test]
fn it_scratch_branches_from_freshly_fetched_origin_default() {
    let fx = fixture();
    let origin = fx._root.path().join("origin.git");
    let other = fx._root.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    fx.git.seed(&other, None, "master", &[("a.txt", "a")]);
    fx.run_git(
        &other,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    std::fs::write(other.join("b.txt"), "b").unwrap();
    fx.run_git(&other, &["add", "."]);
    fx.run_git(&other, &["commit", "-m", "advance"]);
    fx.run_git(&other, &["push", "-f", "origin", "master"]);
    let ensured = ensure_scratch(&fx.git, &fx.project, &fx.vault, REPO, SCRATCH).unwrap();
    assert!(!ensured.reused);
    assert!(ensured.workspace.path.join("b.txt").exists());
    assert_eq!(ensured.workspace.branch.as_deref(), Some("scratch/idea"));
    let again = ensure_scratch(&fx.git, &fx.project, &fx.vault, REPO, SCRATCH).unwrap();
    assert!(again.reused);
}

#[test]
fn it_releasing_a_dirty_scratch_is_refused_and_kept() {
    let fx = fixture();
    let workspace = ensure_scratch(&fx.git, &fx.project, &fx.vault, REPO, SCRATCH)
        .unwrap()
        .workspace;
    std::fs::write(workspace.path.join("new.txt"), "new").unwrap();
    let error =
        release_scratch(&fx.git, &no_sleep, &fx.project, &workspace, &[], &no_merged).unwrap_err();
    assert!(matches!(error, RemoveError::Dirty { .. }));
    assert!(workspace.path.exists());
    assert!(fx
        .run_git(&fx.project, &["for-each-ref", WIP_REF_PREFIX])
        .is_empty());
    assert!(!fx
        .run_git(&fx.project, &["branch", "--list", "scratch/idea"])
        .is_empty());
}

#[test]
fn it_releasing_a_clean_scratch_removes_it_directly() {
    let fx = fixture();
    let workspace = ensure_scratch(&fx.git, &fx.project, &fx.vault, REPO, SCRATCH)
        .unwrap()
        .workspace;
    let removed =
        release_scratch(&fx.git, &no_sleep, &fx.project, &workspace, &[], &no_merged).unwrap();
    assert!(removed.salvaged_ref.is_none());
    assert!(!workspace.path.exists());
    assert!(fx
        .run_git(&fx.project, &["for-each-ref", WIP_REF_PREFIX])
        .is_empty());
}

#[test]
fn it_parallel_creations_of_one_project_all_succeed() {
    let fx = fixture();
    let keys = ["LOC-1", "LOC-2", "LOC-3", "LOC-4"];
    let results: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = keys
            .iter()
            .map(|key| {
                let (git, project, vault) = (&fx.git, &fx.project, &fx.vault);
                scope.spawn(move || ensure(git, project, vault, REPO, key, &[]))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    for (key, result) in keys.iter().zip(results) {
        let ensured = result.unwrap_or_else(|error| panic!("{key}: {error}"));
        assert!(!ensured.reused);
        assert!(ensured.workspace.path.join("a.txt").is_file());
    }
}

#[test]
fn it_lock_contention_is_recognised_from_git_stderr() {
    use crate::worktrees::is_lock_contention;
    assert!(is_lock_contention(
        "fatal: Unable to create '/r/.git/index.lock': File exists."
    ));
    assert!(is_lock_contention(
        "error: could not lock config file /r/.git/config.lock: File exists"
    ));
    assert!(!is_lock_contention(
        "fatal: 'x' is a missing but already registered worktree"
    ));
    assert!(!is_lock_contention("fatal: not a git repository"));
}

/// Runs `FakeGit` except for `worktree add`, which fails `failures` times on a held lock.
struct LockedRunner<'a> {
    git: &'a FakeGit,
    failures: std::sync::atomic::AtomicU32,
    adds: std::sync::atomic::AtomicU32,
    stderr: &'static str,
}

impl aidp_core::process_runner::ProcessRunner for LockedRunner<'_> {
    fn output(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<std::process::Output> {
        use std::sync::atomic::Ordering;
        let is_add = spec.args.iter().any(|arg| arg == "worktree")
            && spec.args.iter().any(|arg| arg == "add");
        if is_add {
            self.adds.fetch_add(1, Ordering::SeqCst);
            if self.failures.load(Ordering::SeqCst) > 0 {
                self.failures.fetch_sub(1, Ordering::SeqCst);
                return Ok(std::process::Output {
                    status: failing_status(),
                    stdout: Vec::new(),
                    stderr: self.stderr.as_bytes().to_vec(),
                });
            }
        }
        self.git.output(spec)
    }

    fn spawn(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<Box<dyn aidp_core::process_runner::SpawnedChild>> {
        self.git.spawn(spec)
    }
}

#[cfg(windows)]
fn failing_status() -> std::process::ExitStatus {
    std::os::windows::process::ExitStatusExt::from_raw(1)
}

#[cfg(unix)]
fn failing_status() -> std::process::ExitStatus {
    std::os::unix::process::ExitStatusExt::from_raw(1 << 8)
}

fn locked_runner<'a>(git: &'a FakeGit, failures: u32, stderr: &'static str) -> LockedRunner<'a> {
    LockedRunner {
        git,
        failures: failures.into(),
        adds: 0.into(),
        stderr,
    }
}

const INDEX_LOCKED: &str = "fatal: Unable to create '/r/.git/index.lock': File exists.";

#[test]
fn it_worktree_add_is_retried_on_a_held_lock() {
    let fx = fixture();
    let runner = locked_runner(&fx.git, 2, INDEX_LOCKED);
    let ensured = crate::worktrees::ensure_with_sleeper(
        &runner,
        &no_sleep,
        &fx.project,
        &fx.vault,
        REPO,
        KEY,
        &[],
    )
    .unwrap();
    assert!(ensured.workspace.path.join("a.txt").is_file());
    assert_eq!(runner.adds.load(std::sync::atomic::Ordering::SeqCst), 3);
}

#[test]
fn it_retry_is_bounded_and_the_error_carries_git_stderr() {
    let fx = fixture();
    let runner = locked_runner(&fx.git, u32::MAX, INDEX_LOCKED);
    let error = crate::worktrees::ensure_with_sleeper(
        &runner,
        &no_sleep,
        &fx.project,
        &fx.vault,
        REPO,
        KEY,
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("index.lock"), "{error}");
    assert_eq!(
        runner.adds.load(std::sync::atomic::Ordering::SeqCst),
        crate::worktrees::LOCK_ATTEMPTS
    );
}

#[test]
fn it_other_git_failures_are_not_retried() {
    let fx = fixture();
    let runner = locked_runner(&fx.git, u32::MAX, "fatal: something else");
    let error = crate::worktrees::ensure_with_sleeper(
        &runner,
        &no_sleep,
        &fx.project,
        &fx.vault,
        REPO,
        KEY,
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("something else"), "{error}");
    assert_eq!(runner.adds.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// Runs `FakeGit` and records the subcommand of every call.
struct RecordingRunner<'a> {
    git: &'a FakeGit,
    subcommands: std::sync::Mutex<Vec<String>>,
}

impl aidp_core::process_runner::ProcessRunner for RecordingRunner<'_> {
    fn output(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<std::process::Output> {
        let subcommand = spec
            .args
            .iter()
            .find(|arg| !arg.starts_with('-') && !Path::new(arg.as_str()).is_absolute())
            .cloned()
            .unwrap_or_default();
        self.subcommands.lock().unwrap().push(subcommand);
        self.git.output(spec)
    }

    fn spawn(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<Box<dyn aidp_core::process_runner::SpawnedChild>> {
        self.git.spawn(spec)
    }
}

fn recording_runner(git: &FakeGit) -> RecordingRunner<'_> {
    RecordingRunner {
        git,
        subcommands: Default::default(),
    }
}

const FETCH: &str = "fetch";

#[test]
fn it_reuse_existing_spawns_no_fetch() {
    let fx = fixture();
    ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    let runner = recording_runner(&fx.git);
    let reused = crate::worktrees::reuse_existing(&runner, &fx.vault, REPO, KEY).unwrap();
    assert!(reused.reused);
    assert_eq!(runner.subcommands.lock().unwrap().as_slice(), ["rev-parse"]);
}

#[test]
fn it_reuse_existing_is_none_without_worktree() {
    let fx = fixture();
    let runner = recording_runner(&fx.git);
    assert!(crate::worktrees::reuse_existing(&runner, &fx.vault, REPO, KEY).is_none());
    assert!(runner.subcommands.lock().unwrap().is_empty());
}

#[test]
fn it_missing_worktree_fetches_then_adds() {
    let fx = fixture();
    let runner = recording_runner(&fx.git);
    let ensured = ensure(&runner, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    assert!(!ensured.reused);
    let calls = runner.subcommands.lock().unwrap();
    let fetch = calls.iter().position(|call| call == FETCH).unwrap();
    let add = calls.iter().position(|call| call == "worktree").unwrap();
    assert_eq!(fetch, 0);
    assert!(fetch < add);
}

fn stale_dir_in_outer_repo(fx: &Fixture) -> PathBuf {
    let path = crate::worktrees::worktree_path(&fx.project.join("vault"), REPO, KEY);
    std::fs::create_dir_all(path.join(".claude")).unwrap();
    std::fs::write(path.join(".claude/settings.local.json"), "{}").unwrap();
    std::fs::write(fx.project.join("dirty.txt"), "outer work").unwrap();
    path
}

#[test]
fn it_stale_dir_nested_in_another_repo_never_commits_there_and_is_cleaned() {
    let fx = fixture();
    let path = stale_dir_in_outer_repo(&fx);
    let head = fx.run_git(&fx.project, &["rev-parse", "HEAD"]);
    let removed = remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap();
    assert_eq!(removed.salvaged_ref, None);
    assert_eq!(fx.run_git(&fx.project, &["rev-parse", "HEAD"]), head);
    assert!(fx.project.join("dirty.txt").exists());
    assert!(!path.exists());
}

#[test]
fn it_stale_dir_with_foreign_files_is_kept_without_any_commit() {
    let fx = fixture();
    let path = stale_dir_in_outer_repo(&fx);
    std::fs::write(path.join("notes.md"), "mine").unwrap();
    let head = fx.run_git(&fx.project, &["rev-parse", "HEAD"]);
    let error = remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap_err();
    assert!(matches!(error, crate::worktrees::RemoveError::Stale { .. }));
    assert_eq!(fx.run_git(&fx.project, &["rev-parse", "HEAD"]), head);
    assert!(path.join("notes.md").exists());
    assert_eq!(modified_count(&fx.git, &path), 0);
}

#[test]
fn it_dirty_worktree_leaves_head_and_branch_untouched() {
    let fx = fixture();
    let path = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[])
        .unwrap()
        .workspace
        .path;
    std::fs::write(path.join("work.txt"), "wip").unwrap();
    let head = fx.run_git(&fx.project, &["rev-parse", "HEAD"]);
    let error = remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap_err();
    assert!(matches!(error, RemoveError::Dirty { .. }));
    assert_eq!(fx.run_git(&fx.project, &["rev-parse", "HEAD"]), head);
    assert!(path.join("work.txt").exists());
}

#[test]
fn it_remove_deletes_empty_ticket_parent_folder() {
    let fx = fixture();
    let path = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[])
        .unwrap()
        .workspace
        .path;
    let parent = path.parent().unwrap().to_path_buf();
    remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap();
    assert!(!path.exists());
    assert!(!parent.exists());
}

#[test]
fn it_release_branch_worktree_cleans_managed_and_refuses_dirty_or_unpushed() {
    let fx = fixture();
    let request = WorktreeCreateRequest {
        path: fx.project.to_string_lossy().to_string(),
        branch: "feat/session-clean".to_string(),
        base: None,
        pr: None,
    };
    let created = create_branch_worktree(&fx.git, &request, None).unwrap();
    let wt_path = PathBuf::from(&created.path);
    let deleted = release_branch_worktree(
        &fx.git,
        &no_sleep,
        &fx.project,
        &wt_path,
        Some(&created.branch),
        &claude_dirs(),
        &no_merged,
    )
    .unwrap();
    assert_eq!(deleted.as_deref(), Some("feat/session-clean"));
    assert!(!wt_path.exists());
    assert!(fx
        .run_git(&fx.project, &["branch", "--list", "feat/session-clean"])
        .is_empty());

    let outside = fx.project.join("other-dir");
    std::fs::create_dir_all(&outside).unwrap();
    let ignored = release_branch_worktree(
        &fx.git,
        &no_sleep,
        &fx.project,
        &outside,
        None,
        &claude_dirs(),
        &no_merged,
    )
    .unwrap();
    assert_eq!(ignored, None);
    assert!(outside.exists());

    let dirty_req = WorktreeCreateRequest {
        path: fx.project.to_string_lossy().to_string(),
        branch: "feat/session-dirty".to_string(),
        base: None,
        pr: None,
    };
    let dirty = create_branch_worktree(&fx.git, &dirty_req, None).unwrap();
    let dirty_path = PathBuf::from(&dirty.path);
    std::fs::write(dirty_path.join("edit.txt"), "wip").unwrap();
    let error = release_branch_worktree(
        &fx.git,
        &no_sleep,
        &fx.project,
        &dirty_path,
        Some(&dirty.branch),
        &claude_dirs(),
        &no_merged,
    )
    .unwrap_err();
    assert!(matches!(error, RemoveError::Dirty { .. }));
    assert!(dirty_path.exists());
}

#[test]
fn it_remove_with_merged_oid_and_branch_sweep_handle_squash_merge() {
    let fx = fixture();
    let path = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[])
        .unwrap()
        .workspace
        .path;
    std::fs::write(path.join("squashed.txt"), "done").unwrap();
    fx.run_git(&path, &["add", "squashed.txt"]);
    fx.run_git(&path, &["commit", "-m", "squash commit"]);
    let oid = fx.run_git(&path, &["rev-parse", "HEAD"]);
    let err = remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap_err();
    assert!(matches!(err, RemoveError::Dirty { .. }));
    remove_with_merged_oid(
        &fx.git,
        &no_sleep,
        &fx.project,
        &path,
        KEY,
        Some(&oid),
        &claude_dirs(),
    )
    .unwrap();
    assert!(!path.exists());
    assert!(fx
        .run_git(&fx.project, &["branch", "--list", "feat/LOC-1"])
        .is_empty());

    fx.run_git(&fx.project, &["branch", "feat/merged-pr"]);
    fx.run_git(&fx.project, &["checkout", "-b", "feat/squashed-pr"]);
    std::fs::write(fx.project.join("s2.txt"), "s2").unwrap();
    fx.run_git(&fx.project, &["add", "s2.txt"]);
    fx.run_git(&fx.project, &["commit", "-m", "s2"]);
    let squashed_oid = fx.run_git(&fx.project, &["rev-parse", "HEAD"]);
    fx.run_git(&fx.project, &["checkout", "-b", "feat/unmerged"]);
    std::fs::write(fx.project.join("u.txt"), "u").unwrap();
    fx.run_git(&fx.project, &["add", "u.txt"]);
    fx.run_git(&fx.project, &["commit", "-m", "u"]);
    fx.run_git(&fx.project, &["checkout", "master"]);

    let deleted = sweep_merged_branches(
        &fx.git,
        &fx.project,
        &[("feat/squashed-pr".to_string(), squashed_oid)],
    );
    assert!(
        deleted.contains(&"feat/merged-pr".to_string()),
        "{deleted:?}"
    );
    assert!(
        deleted.contains(&"feat/squashed-pr".to_string()),
        "{deleted:?}"
    );
    assert!(
        !deleted.contains(&"feat/unmerged".to_string()),
        "{deleted:?}"
    );
    assert!(!fx
        .run_git(&fx.project, &["branch", "--list", "feat/unmerged"])
        .is_empty());
}

#[test]
fn it_unlisted_leftover_dir_is_cleaned_and_registration_pruned() {
    let fx = fixture();
    let path = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[])
        .unwrap()
        .workspace
        .path;
    std::fs::remove_dir_all(&path).unwrap();
    std::fs::create_dir_all(path.join(".claude")).unwrap();
    remove(&fx.git, &no_sleep, &fx.project, &path, KEY, &claude_dirs()).unwrap();
    assert!(!path.exists());
    let list = fx.run_git(&fx.project, &["worktree", "list", "--porcelain"]);
    assert!(!list.contains("LOC-1"), "{list}");
}

fn claude_dirs() -> Vec<String> {
    vec![".claude".to_string()]
}

#[test]
fn it_a_ticket_worktree_deleted_by_hand_is_recreated() {
    let fx = fixture();
    let first = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    std::fs::remove_dir_all(&first.workspace.path).unwrap();
    assert!(existing_for_branch(&fx.git, &fx.project, &fx.vault, REPO, "feat/LOC-1").is_none());
    let again = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    assert!(!again.reused);
    assert!(again.workspace.path.join("a.txt").is_file());
}

#[test]
fn it_a_ticket_worktree_on_an_unrelated_branch_is_refused() {
    let fx = fixture();
    let first = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    fx.run_git(&first.workspace.path, &["checkout", "-b", "wip"]);
    assert!(existing_for_branch(&fx.git, &fx.project, &fx.vault, REPO, "feat/LOC-1").is_none());
    let error = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap_err();
    assert!(error.to_string().contains("another branch"), "{error}");
}

#[test]
fn it_a_ticket_worktree_on_the_fix_branch_is_reused_and_reported_as_such() {
    let fx = fixture();
    let first = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    fx.run_git(&first.workspace.path, &["checkout", "-b", "fix/LOC-1"]);
    let again = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    assert!(again.reused);
    assert_eq!(again.workspace.branch.as_deref(), Some("fix/LOC-1"));
}

#[test]
fn it_a_reused_worktree_gets_the_local_files_its_creation_missed() {
    let fx = fixture();
    let copy = vec![".aidp/*.json".to_string()];
    let first = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[]).unwrap();
    std::fs::create_dir_all(fx.project.join(".aidp")).unwrap();
    std::fs::write(fx.project.join(".aidp/local.json"), "{}").unwrap();
    let again = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &copy).unwrap();
    assert!(again.reused);
    let copied = first.workspace.path.join(".aidp/local.json");
    assert_eq!(std::fs::read_to_string(copied).unwrap(), "{}");
}

/// Git on Windows with a held file: the first `worktree remove` drops the registration and fails,
/// the next ones no longer know the directory.
struct PartialRemoveRunner<'a> {
    git: &'a FakeGit,
    project: &'a Path,
    worktree: &'a Path,
    removes: std::sync::atomic::AtomicU32,
}

impl aidp_core::process_runner::ProcessRunner for PartialRemoveRunner<'_> {
    fn output(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<std::process::Output> {
        let is_remove = spec.args.iter().any(|arg| arg == "worktree")
            && spec.args.iter().any(|arg| arg == "remove");
        if !is_remove {
            return self.git.output(spec);
        }
        let stderr = if self
            .removes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            == 0
        {
            std::fs::remove_file(self.worktree.join(".git"))?;
            self.git.run(self.project, &["worktree", "prune"]).unwrap();
            "error: failed to delete: Permission denied"
        } else {
            "fatal: it is not a working tree"
        };
        Ok(std::process::Output {
            status: failing_status(),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        })
    }

    fn spawn(
        &self,
        spec: &aidp_core::process_runner::ProcessSpec,
    ) -> std::io::Result<Box<dyn aidp_core::process_runner::SpawnedChild>> {
        self.git.spawn(spec)
    }
}

#[test]
fn it_a_removal_that_lost_the_registration_still_deletes_the_directory_and_branch() {
    let fx = fixture();
    let path = ensure(&fx.git, &fx.project, &fx.vault, REPO, KEY, &[])
        .unwrap()
        .workspace
        .path;
    let runner = PartialRemoveRunner {
        git: &fx.git,
        project: &fx.project,
        worktree: &path,
        removes: Default::default(),
    };
    crate::worktrees::remove(&runner, &no_sleep, &fx.project, &path, KEY, &[]).unwrap();
    assert!(!path.exists());
    let branch = ["rev-parse", "--verify", "refs/heads/feat/LOC-1"];
    assert!(fx.git.run(&fx.project, &branch).is_err());
}

#[test]
fn it_a_scratch_worktree_add_is_retried_on_a_held_lock() {
    let fx = fixture();
    let runner = locked_runner(&fx.git, 1, INDEX_LOCKED);
    let ensured = ensure_scratch(&runner, &fx.project, &fx.vault, REPO, SCRATCH).unwrap();
    assert!(ensured.workspace.path.join("a.txt").is_file());
}

#[test]
fn it_a_pr_worktree_add_is_retried_on_a_held_lock() {
    let fx = fixture();
    advance_origin(&fx, "topic", "b.txt");
    let runner = locked_runner(&fx.git, 1, INDEX_LOCKED);
    let ensured = ensure_pr_worktree(&runner, &fx.project, &fx.vault, REPO, 7, "topic").unwrap();
    assert!(ensured.workspace.path.join("b.txt").is_file());
}
