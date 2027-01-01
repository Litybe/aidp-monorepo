use super::*;
use crate::commands::flow::git_branch;
use crate::models::payload::Payload;
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use aidp_testkit::fake_git::FakeGit;
use aidp_testkit::write_file::write_file;
use aidp_tickets::model::{IssueType, Ticket};
use aidp_tickets::store::TicketStore;
use std::path::PathBuf;
use std::sync::Arc;

/// The in-memory `git` shared by a repository, its clones and the context under test.
#[derive(Clone, Default)]
struct SharedGit(Arc<FakeGit>);

impl ProcessRunner for SharedGit {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.0.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.0.spawn(spec)
    }
}

struct Repo {
    _root: tempfile::TempDir,
    dir: PathBuf,
    ctx: Ctx,
    git: SharedGit,
}

impl Repo {
    fn new(root: tempfile::TempDir, dir: PathBuf, git: SharedGit) -> Self {
        let mut ctx = Ctx::for_test(dir.clone(), None);
        ctx.runner = std::sync::Arc::new(git.clone());
        Self {
            _root: root,
            dir,
            ctx,
            git,
        }
    }

    fn git(&self, args: &[&str]) -> String {
        self.git.0.run(&self.dir, args).unwrap()
    }
}

/// A repository on `main`, a Unity project when `unity` is set.
fn repo(unity: bool) -> Repo {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("game");
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = vec![("Assets/a.txt", "a")];
    if unity {
        files.push((
            "ProjectSettings/ProjectVersion.txt",
            "m_EditorVersion: 6000",
        ));
    }
    let git = SharedGit::default();
    git.0.seed(&dir, None, "main", &files);
    Repo::new(root, dir, git)
}

#[test]
fn untracked_meta_of_the_editor_is_not_dirty_in_a_unity_project() {
    let repo = repo(true);
    write_file(&repo.dir, "Assets/Sprites/logo.png.meta", "guid");
    write_file(&repo.dir, "Assets/Sprites/logo.aseprite.meta", "guid");
    assert_eq!(
        dirty_files(&repo.ctx, &repo.dir).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn untracked_meta_is_dirty_outside_a_unity_project() {
    let repo = repo(false);
    write_file(&repo.dir, "Assets/logo.png.meta", "guid");
    let files = dirty_files(&repo.ctx, &repo.dir).unwrap();
    assert_eq!(files, ["?? Assets/logo.png.meta"]);
}

#[test]
fn other_untracked_and_modified_tracked_files_stay_dirty() {
    let repo = repo(true);
    write_file(&repo.dir, "Assets/logo.png", "png");
    write_file(&repo.dir, "Assets/a.txt", "changed");
    write_file(&repo.dir, "Assets/logo.png.meta", "guid");
    let files = dirty_files(&repo.ctx, &repo.dir).unwrap();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.contains(&"?? Assets/logo.png".to_string()));
    assert!(files.iter().any(|file| file.ends_with("Assets/a.txt")));
}

#[test]
fn a_line_ending_only_change_is_not_dirty_but_a_content_change_is() {
    let repo = repo(true);
    write_file(
        &repo.dir,
        "Assets/crlf.txt",
        "one
two
",
    );
    repo.git(&["config", "core.autocrlf", "false"]);
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "crlf"]);
    write_file(
        &repo.dir,
        "Assets/crlf.txt",
        "one
two
",
    );
    assert!(dirty_files(&repo.ctx, &repo.dir).unwrap().is_empty());
    write_file(
        &repo.dir,
        "Assets/crlf.txt",
        "one
three
",
    );
    assert_eq!(dirty_files(&repo.ctx, &repo.dir).unwrap().len(), 1);
}

#[test]
fn a_modified_tracked_meta_is_dirty() {
    let repo = repo(true);
    write_file(&repo.dir, "Assets/b.png.meta", "one");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "meta"]);
    write_file(&repo.dir, "Assets/b.png.meta", "two");
    let files = dirty_files(&repo.ctx, &repo.dir).unwrap();
    assert_eq!(files.len(), 1, "{files:?}");
}

#[test]
fn editor_owned_files_are_not_dirty_in_a_unity_project() {
    let repo = repo(true);
    write_file(
        &repo.dir,
        "ProjectSettings/ProjectVersion.txt",
        "m_EditorVersion: 6001",
    );
    write_file(&repo.dir, "Packages/packages-lock.json", "{}");
    assert_eq!(
        dirty_files(&repo.ctx, &repo.dir).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn restore_goes_back_to_base_despite_untracked_meta() {
    let repo = repo(true);
    repo.git(&["switch", "-c", "feat/GH-252"]);
    write_file(&repo.dir, "Assets/logo.png.meta", "guid");
    let output = git_restore(&repo.ctx, "GH-252").unwrap();
    assert!(
        matches!(output.payload, Payload::Text(ref text) if text.contains("\"restored\":true"))
    );
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
    assert!(repo.dir.join("Assets/logo.png.meta").is_file());
}

#[test]
fn switch_removes_an_untracked_meta_that_the_target_branch_tracks() {
    let repo = repo(true);
    repo.git(&["switch", "-c", "feat/GH-1"]);
    write_file(&repo.dir, "Assets/logo.png.meta", "from the branch");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "meta"]);
    repo.git(&["switch", "main"]);
    write_file(&repo.dir, "Assets/logo.png.meta", "from the editor");
    switch(&repo.ctx, &repo.dir, &[git::SWITCH, "feat/GH-1"]).unwrap();
    assert_eq!(repo.git(&["branch", "--show-current"]), "feat/GH-1");
    assert_eq!(
        std::fs::read_to_string(repo.dir.join("Assets/logo.png.meta")).unwrap(),
        "from the branch"
    );
}

#[test]
fn switch_keeps_the_failure_outside_a_unity_project() {
    let repo = repo(false);
    repo.git(&["switch", "-c", "feat/GH-1"]);
    write_file(&repo.dir, "Assets/logo.png.meta", "from the branch");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "meta"]);
    repo.git(&["switch", "main"]);
    write_file(&repo.dir, "Assets/logo.png.meta", "mine");
    assert!(switch(&repo.ctx, &repo.dir, &[git::SWITCH, "feat/GH-1"]).is_err());
    assert_eq!(
        std::fs::read_to_string(repo.dir.join("Assets/logo.png.meta")).unwrap(),
        "mine"
    );
}

#[test]
fn overwritten_metas_are_read_from_git_stderr() {
    let stderr = "error: The following untracked working tree files would be overwritten by checkout:\n\tAssets/a.png.meta\n\tAssets/b.cs\nPlease move or remove them before you switch branches.\nAborting\n";
    assert_eq!(overwritten_metas(stderr), ["Assets/a.png.meta"]);
}

/// `origin` (a dev checkout with the ticket branch pushed) and a separate clone of it where the
/// branch exists only as `origin/<branch>`.
fn clone_of(repo: &Repo) -> Repo {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("test-checkout");
    repo.git.0.clone_repo(&repo.dir, &dir);
    Repo::new(root, dir, repo.git.clone())
}

#[test]
fn checkout_takes_a_branch_that_exists_only_on_origin() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    origin.git(&["switch", "-c", "feat/GH-9"]);
    write_file(&origin.dir, "Assets/new.txt", "from the dev worktree");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "work"]);
    origin.git(&["switch", "main"]);
    assert!(clone.git(&["branch", "--list", "feat/GH-9"]).is_empty());

    let output = git_checkout(&clone.ctx, "GH-9").unwrap();
    assert!(
        matches!(output.payload, Payload::Text(ref text) if text.contains("\"blocked\":false"))
    );
    assert_eq!(clone.git(&["branch", "--show-current"]), "feat/GH-9");
    assert!(clone.dir.join("Assets/new.txt").is_file());
}

#[test]
fn checkout_reuses_a_local_branch_and_fast_forwards_it_to_origin() {
    let origin = repo(true);
    origin.git(&["switch", "-c", "feat/GH-9"]);
    let clone = clone_of(&origin);
    clone.git(&["switch", "main"]);
    write_file(&origin.dir, "Assets/fix.txt", "pushed fix");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "fix"]);
    origin.git(&["switch", "main"]);

    git_checkout(&clone.ctx, "GH-9").unwrap();
    assert_eq!(clone.git(&["branch", "--show-current"]), "feat/GH-9");
    assert!(clone.dir.join("Assets/fix.txt").is_file());
}

#[test]
fn checkout_creates_a_missing_branch_from_the_up_to_date_origin_base() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    write_file(&origin.dir, "Assets/later.txt", "merged after the clone");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "later"]);

    let output = git_checkout(&clone.ctx, "GH-10").unwrap();
    assert!(matches!(output.payload, Payload::Text(ref text) if text.contains("\"created\":true")));
    assert_eq!(clone.git(&["branch", "--show-current"]), "feat/GH-10");
    assert!(clone.dir.join("Assets/later.txt").is_file());
}

#[test]
fn restore_goes_back_to_base_and_pulls_it() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    clone.git(&["switch", "-c", "feat/GH-9"]);
    write_file(&origin.dir, "Assets/merged.txt", "merged on main");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "merged"]);

    let output = git_restore(&clone.ctx, "GH-9").unwrap();
    assert!(matches!(output.payload, Payload::Text(ref text) if text.contains("\"pulled\":true")));
    assert_eq!(clone.git(&["branch", "--show-current"]), "main");
    assert!(clone.dir.join("Assets/merged.txt").is_file());
}

#[test]
fn forced_checkout_discards_local_changes_but_keeps_the_editor_version() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    write_file(&clone.dir, "Assets/a.txt", "rewritten by the editor");
    write_file(
        &clone.dir,
        "ProjectSettings/ProjectVersion.txt",
        "m_EditorVersion: 6000.6.8f1",
    );
    // Without force the checkout is blocked on the dirty tracked file.
    let blocked = checkout_in(&clone.ctx, "GH-12", false).unwrap();
    assert!(
        matches!(blocked.payload, Payload::Text(ref text) if text.contains("\"blocked\":true"))
    );

    let output =
        keeping_editor_version(&clone.ctx, true, || checkout_in(&clone.ctx, "GH-12", true))
            .unwrap();
    assert!(
        matches!(output.payload, Payload::Text(ref text) if text.contains("\"blocked\":false"))
    );
    assert_eq!(clone.git(&["branch", "--show-current"]), "feat/GH-12");
    assert_eq!(
        std::fs::read_to_string(clone.dir.join("Assets/a.txt")).unwrap(),
        "a"
    );
    assert_eq!(
        std::fs::read_to_string(clone.dir.join("ProjectSettings/ProjectVersion.txt")).unwrap(),
        "m_EditorVersion: 6000.6.8f1"
    );
    assert!(clone
        .git(&["ls-files", "-v"])
        .contains("S ProjectSettings/ProjectVersion.txt"));
    assert_eq!(clone.git(&["status", "--porcelain"]), "");

    let restored =
        keeping_editor_version(&clone.ctx, true, || restore_in(&clone.ctx, "GH-12", true)).unwrap();
    assert!(
        matches!(restored.payload, Payload::Text(ref text) if text.contains("\"restored\":true"))
    );
    assert_eq!(clone.git(&["branch", "--show-current"]), "");
    assert_eq!(
        std::fs::read_to_string(clone.dir.join("ProjectSettings/ProjectVersion.txt")).unwrap(),
        "m_EditorVersion: 6000.6.8f1"
    );
}

const BASE_BRANCH: &str = "main";
const REMOTE_BASE: &str = "origin/main";
const TEST_BRANCH: &str = "feat/GH-13";
const TEST_KEY: &str = "GH-13";
const INTERACTIVE_DIR: &str = "interactive";
const MERGED_FILE: &str = "Assets/merged.txt";

#[test]
fn forced_restore_detaches_on_origin_base_held_by_another_worktree() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    clone.git(&["switch", "-c", TEST_BRANCH]);
    let interactive = clone._root.path().join(INTERACTIVE_DIR);
    clone.git(&[
        "worktree",
        "add",
        &interactive.to_string_lossy(),
        BASE_BRANCH,
    ]);
    write_file(&origin.dir, MERGED_FILE, "merged on main");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "merged"]);

    let restored = restore_in(&clone.ctx, TEST_KEY, true).unwrap();
    assert!(
        matches!(restored.payload, Payload::Text(ref text) if text.contains("\"restored\":true"))
    );
    assert_eq!(clone.git(&["branch", "--show-current"]), "");
    assert_eq!(
        clone.git(&["rev-parse", "HEAD"]),
        clone.git(&["rev-parse", REMOTE_BASE])
    );
    assert!(clone.dir.join(MERGED_FILE).is_file());
}

const BUG_KEY: &str = "GH-7";
const PARENT_BRANCH: &str = "feat/GH-5";
const BUG_BRANCH: &str = "fix/GH-7";
const BUG_SERVICE: &str = "svc";
const BUG_REPO: &str = "Litybe/PixelHood";
const BUG_NUMBER: u64 = 7;

/// Gives `repo` a vault holding the bug ticket `GH-7` whose marker base is `feat/GH-5`.
fn with_bug_ticket(repo: &mut Repo) {
    use aidp_tickets::model::{Autopilot, Priority, Source, Status};
    use aidp_tickets::models::enums::issue_state::IssueState;
    use aidp_tickets::models::github_meta::GithubMeta;
    let vault = repo._root.path().join("vault");
    std::mem::forget(aidp_state::vault_binding::IsolatedState::bind(&vault).unwrap());
    let store = TicketStore::open(&vault).unwrap();
    let now = chrono::Utc::now();
    let mut ticket = Ticket {
        key: BUG_KEY.to_string(),
        source: Source::Github,
        r#type: IssueType::Bug,
        summary: BUG_KEY.to_string(),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: Priority::Medium.rank(),
        service: BUG_SERVICE.to_string(),
        template: None,
        track: None,
        route: None,
        flow: None,
        labels: Vec::new(),
        components: Vec::new(),
        epic: None,
        assignee: None,
        milestone: None,
        created: now,
        updated: now,
        github: Some(GithubMeta {
            repo: BUG_REPO.to_string(),
            number: BUG_NUMBER,
            url: String::new(),
            state: IssueState::Open,
            synced_at: None,
            blocked_by: Vec::new(),
            base_branch: Some(PARENT_BRANCH.to_string()),
            parent: None,
        }),
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    };
    store
        .save(&mut ticket, "", &serde_yaml::Mapping::new())
        .unwrap();
    repo.ctx.globals.vault = Some(vault);
}

/// Pushes a commit adding `file` on a new branch `branch` of `origin`, then returns to `main`.
fn push_branch_with(origin: &Repo, branch: &str, file: &str) {
    origin.git(&["switch", "-c", branch]);
    write_file(&origin.dir, file, "content");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "work"]);
    origin.git(&["switch", "main"]);
}

#[test]
fn git_branch_fetches_and_branches_a_bug_from_the_up_to_date_parent() {
    let origin = repo(true);
    let mut clone = clone_of(&origin);
    with_bug_ticket(&mut clone);
    push_branch_with(&origin, PARENT_BRANCH, "Assets/parent.txt");

    git_branch(&clone.ctx, BUG_KEY).unwrap();

    assert_eq!(clone.git(&["branch", "--show-current"]), BUG_BRANCH);
    assert!(clone.dir.join("Assets/parent.txt").is_file());
}

#[test]
fn git_branch_errors_when_the_parent_branch_exists_nowhere() {
    let origin = repo(true);
    let mut clone = clone_of(&origin);
    with_bug_ticket(&mut clone);

    assert!(git_branch(&clone.ctx, BUG_KEY).is_err());
}

#[test]
fn checkout_creates_a_bug_branch_from_its_marker_base() {
    let origin = repo(true);
    let mut clone = clone_of(&origin);
    with_bug_ticket(&mut clone);
    push_branch_with(&origin, PARENT_BRANCH, "Assets/parent.txt");

    let output = checkout_in(&clone.ctx, BUG_KEY, false).unwrap();

    assert!(matches!(output.payload, Payload::Text(ref text) if text.contains("\"created\":true")));
    assert_eq!(clone.git(&["branch", "--show-current"]), BUG_BRANCH);
    assert!(clone.dir.join("Assets/parent.txt").is_file());
}

/// A clone whose local `feat/GH-9` diverged from the `origin/feat/GH-9` it tracks.
fn diverged_clone() -> (Repo, Repo) {
    let origin = repo(true);
    origin.git(&["switch", "-c", "feat/GH-9"]);
    let clone = clone_of(&origin);
    write_file(&clone.dir, "Assets/local.txt", "local only");
    clone.git(&["add", "."]);
    clone.git(&["commit", "-m", "local"]);
    clone.git(&["switch", "main"]);
    write_file(&origin.dir, "Assets/remote.txt", "pushed fix");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "remote"]);
    origin.git(&["switch", "main"]);
    (origin, clone)
}

#[test]
fn test_checkout_lands_on_the_latest_origin_even_when_the_local_branch_diverged() {
    let (_origin, clone) = diverged_clone();

    let output = checkout_in(&clone.ctx, "GH-9", true).unwrap();

    assert!(
        matches!(output.payload, Payload::Text(ref text) if text.contains("\"blocked\":false"))
    );
    assert!(clone.dir.join("Assets/remote.txt").is_file());
    assert!(!clone.dir.join("Assets/local.txt").exists());
}

#[test]
fn checkout_outside_a_test_checkout_blocks_instead_of_testing_stale_code() {
    let (_origin, clone) = diverged_clone();

    let output = checkout_in(&clone.ctx, "GH-9", false).unwrap();

    assert!(matches!(
        output.payload,
        Payload::Text(ref text) if text.contains("\"blocked_reason\":\"stale-branch\"")
    ));
}

/// Git whose `merge` always fails, as git does when a local change is in the way.
struct RefusedMerge(SharedGit);

impl ProcessRunner for RefusedMerge {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        let mut spec = spec.clone();
        if spec.args.iter().any(|arg| arg == "merge") {
            spec.args.push("--abort".to_string());
        }
        self.0.output(&spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.0.spawn(spec)
    }
}

#[test]
fn a_local_change_that_stops_the_fast_forward_is_reported_as_a_dirty_checkout() {
    let origin = repo(true);
    origin.git(&["switch", "-c", "feat/GH-9"]);
    let mut clone = clone_of(&origin);
    write_file(&origin.dir, "Assets/a.txt", "pushed fix");
    origin.git(&["add", "."]);
    origin.git(&["commit", "-m", "fix"]);
    write_file(&clone.dir, "Assets/a.txt", "uncommitted");
    clone.ctx.runner = Arc::new(RefusedMerge(clone.git.clone()));

    let output = checkout_in(&clone.ctx, "GH-9", false).unwrap();

    assert!(matches!(
        output.payload,
        Payload::Text(ref text) if text.contains("\"blocked_reason\":\"dirty-checkout\"")
    ));
}

#[test]
fn git_branch_takes_a_remote_branch_of_a_main_repository_without_origin_head_ref() {
    let origin = repo(true);
    let clone = clone_of(&origin);
    push_branch_with(&origin, "feat/GH-20", "Assets/work.txt");

    git_branch(&clone.ctx, "GH-20").unwrap();

    assert_eq!(clone.git(&["branch", "--show-current"]), "feat/GH-20");
}

#[test]
fn an_editor_version_that_cannot_be_written_back_fails_the_checkout() {
    let repo = repo(true);
    let file = repo.dir.join(UNITY_PROJECT_MARKER);

    let result = keeping_editor_version(&repo.ctx, true, || {
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        Ok(())
    });

    let message = result.unwrap_err().to_string();
    assert!(message.starts_with("cannot restore "), "{message}");
}

#[test]
fn a_missing_editor_version_file_still_loses_its_skip_worktree_flag() {
    let repo = repo(true);
    repo.git(&["update-index", "--skip-worktree", UNITY_PROJECT_MARKER]);
    std::fs::remove_file(repo.dir.join(UNITY_PROJECT_MARKER)).unwrap();

    keeping_editor_version(&repo.ctx, true, || Ok(())).unwrap();

    assert!(!repo
        .git(&["ls-files", "-v"])
        .contains("S ProjectSettings/ProjectVersion.txt"));
}

/// The shared `git`, counting the `diff` calls it answers.
struct CountingGit {
    inner: SharedGit,
    diffs: Arc<std::sync::atomic::AtomicUsize>,
}

impl ProcessRunner for CountingGit {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        if spec.args.iter().any(|arg| arg == "diff") {
            self.diffs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        self.inner.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.inner.spawn(spec)
    }
}

#[test]
fn modified_files_are_compared_with_one_diff() {
    let mut repo = repo(false);
    write_file(&repo.dir, "Assets/b.txt", "b");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-m", "b"]);
    write_file(&repo.dir, "Assets/a.txt", "changed");
    write_file(&repo.dir, "Assets/b.txt", "changed");
    let diffs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    repo.ctx.runner = Arc::new(CountingGit {
        inner: repo.git.clone(),
        diffs: diffs.clone(),
    });
    assert_eq!(dirty_files(&repo.ctx, &repo.dir).unwrap().len(), 2);
    assert_eq!(diffs.load(std::sync::atomic::Ordering::SeqCst), 1);
}
