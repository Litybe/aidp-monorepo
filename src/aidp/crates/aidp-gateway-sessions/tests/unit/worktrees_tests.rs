use super::*;
use crate::models::enums::dirty_reason::DirtyReason;
use std::io;
use std::process::{ExitStatus, Output};
use std::sync::Mutex;

use aidp_core::process_runner::SpawnedChild;
use aidp_core::vault::WORKTREE_ROOT_ENV_VAR;
use aidp_testkit::EnvGuard;

const HOME_VARIABLES: [&str; 2] = ["HOME", "USERPROFILE"];

struct Rule {
    needle: &'static str,
    code: i32,
    stdout: String,
}

#[derive(Default)]
struct FakeRunner {
    rules: Vec<Rule>,
    calls: Mutex<Vec<String>>,
    cwds: Mutex<Vec<Option<PathBuf>>>,
}

impl FakeRunner {
    fn rule(mut self, needle: &'static str, code: i32, stdout: &str) -> Self {
        self.rules.push(Rule {
            needle,
            code,
            stdout: stdout.to_string(),
        });
        self
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn count(&self, needle: &str) -> usize {
        self.calls()
            .iter()
            .filter(|call| call.contains(needle))
            .count()
    }
}

fn status(code: i32) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(code << 8)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code as u32)
    }
}

impl ProcessRunner for FakeRunner {
    fn output(&self, spec: &ProcessSpec) -> io::Result<Output> {
        let line = spec.args.join(" ");
        self.calls.lock().unwrap().push(line.clone());
        self.cwds.lock().unwrap().push(spec.cwd.clone());
        let rule = self.rules.iter().find(|rule| line.contains(rule.needle));
        let toplevel = line
            .contains("--show-toplevel")
            .then(|| spec.cwd.clone().unwrap_or_default().display().to_string());
        let (code, stdout) = match (rule, toplevel) {
            (Some(rule), _) => (rule.code, rule.stdout.clone()),
            (None, Some(dir)) => (0, dir),
            (None, None) => (0, String::new()),
        };
        let stderr = if code == 0 {
            Vec::new()
        } else {
            stdout.clone().into_bytes()
        };
        Ok(Output {
            status: status(code),
            stdout: stdout.into_bytes(),
            stderr,
        })
    }

    fn spawn(&self, _spec: &ProcessSpec) -> io::Result<Box<dyn SpawnedChild>> {
        Err(io::Error::other("spawn unused"))
    }
}

const PORCELAIN: &str = "worktree C:/CODE/repo\nHEAD aaa111\nbranch refs/heads/master\n\n\
worktree C:/CODE/AIDP/Pipelines/repo/K-1/.worktree\nHEAD bbb222\nbranch refs/heads/feat/K-1\n\n\
worktree C:/tmp/detached\nHEAD ccc333\ndetached\nlocked reason\n\n\
worktree C:/CODE/AIDP/Pipelines/repo/K-2/.worktree\nHEAD ddd444\nbranch refs/heads/feat/K-2\nprunable gone\n";

fn nowhere() -> PathBuf {
    PathBuf::from("/nowhere")
}

fn no_sleep(_: Duration) {}

/// Pins the default worktrees root: no `AIDP_WORKTREE_ROOT`, a home without `~/.aidp/config.json`.
fn default_root(home: &Path) -> EnvGuard {
    let home = home.to_string_lossy();
    let mut pairs: Vec<(&str, Option<&str>)> = vec![(WORKTREE_ROOT_ENV_VAR, None)];
    pairs.extend(HOME_VARIABLES.map(|name| (name, Some(home.as_ref()))));
    EnvGuard::with(&pairs)
}

#[test]
fn worktree_path_joins_the_ticket_layout() {
    let home = tempfile::tempdir().unwrap();
    let _env = default_root(home.path());
    let path = worktree_path(Path::new("/v"), "repo", "K-1");
    assert_eq!(path, Path::new("/v/Pipelines/repo/K-1/.worktree"));
}

#[test]
fn parse_worktree_list_reads_every_field() {
    let entries = parse_worktree_list(PORCELAIN);
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[1].branch.as_deref(), Some("feat/K-1"));
    assert_eq!(entries[1].head, "bbb222");
    assert!(entries[2].detached && entries[2].locked && entries[2].branch.is_none());
    assert!(entries[3].prunable);
    assert!(!entries[0].prunable && !entries[0].locked);
}

#[test]
fn under_pipelines_keeps_only_vault_worktrees() {
    let home = tempfile::tempdir().unwrap();
    let _env = default_root(home.path());
    let entries = parse_worktree_list(PORCELAIN);
    let kept = under_pipelines(&entries, Path::new("C:/CODE/AIDP"));
    let branches: Vec<_> = kept.iter().filter_map(|e| e.branch.as_deref()).collect();
    assert_eq!(branches, ["feat/K-1", "feat/K-2"]);
}

#[test]
fn needs_salvage_counts_tracked_and_untracked_not_ignored() {
    assert!(needs_salvage(" M src/a.rs\n"));
    assert!(needs_salvage("?? new.txt\n"));
    assert!(!needs_salvage("!! target/\n"));
    assert!(!needs_salvage(""));
    assert!(needs_salvage("!! target/\n?? new.txt\n"));
}

#[test]
fn default_branch_prefers_origin_head_then_master_then_main() {
    assert_eq!(
        default_branch(Some("refs/remotes/origin/develop\n"), true, true).as_deref(),
        Some("develop")
    );
    assert_eq!(default_branch(None, true, true).as_deref(), Some("master"));
    assert_eq!(default_branch(None, false, true).as_deref(), Some("main"));
    assert_eq!(default_branch(None, false, false), None);
}

#[test]
fn workspace_key_ignores_separator_style() {
    let slash = Workspace {
        kind: WorkspaceKind::Ticket,
        path: PathBuf::from("a/b/"),
        branch: None,
        name: None,
    };
    let back = Workspace {
        path: PathBuf::from("a\\b"),
        ..slash.clone()
    };
    assert_eq!(slash.key(), back.key());
}

#[test]
fn workspace_serializes_camel_case_lowercase_kind() {
    let workspace = Workspace {
        kind: WorkspaceKind::Project,
        path: PathBuf::from("p"),
        branch: Some("b".into()),
        name: None,
    };
    let json = serde_json::to_value(&workspace).unwrap();
    assert_eq!(json["kind"], "project");
    assert_eq!(json["branch"], "b");
}

#[test]
fn ensure_creates_from_origin_default_branch() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default()
        .rule("symbolic-ref", 0, "refs/remotes/origin/master\n")
        .rule("show-ref --verify --quiet refs/heads/feat/K-1", 1, "")
        .rule(
            "show-ref --verify --quiet refs/remotes/origin/feat/K-1",
            1,
            "",
        )
        .rule(
            "worktree list",
            0,
            "worktree C:/CODE/repo\nHEAD a\nbranch refs/heads/master\n",
        );
    let ensured = ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert!(!ensured.reused);
    assert_eq!(ensured.workspace.branch.as_deref(), Some("feat/K-1"));
    assert_eq!(runner.count("worktree add -b feat/K-1"), 1);
    assert!(runner
        .calls()
        .iter()
        .any(|call| call.contains("worktree add -b feat/K-1") && call.ends_with(" origin/master")));
}

#[test]
fn ensure_resumes_the_branch_only_the_remote_still_has() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default()
        .rule("show-ref --verify --quiet refs/heads/feat/K-1", 1, "")
        .rule(
            "worktree list",
            0,
            "worktree C:/CODE/repo\nHEAD a\nbranch refs/heads/master\n",
        );
    ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert!(runner.calls().iter().any(
        |call| call.contains("worktree add -b feat/K-1") && call.ends_with(" origin/feat/K-1")
    ));
}

#[test]
fn ensure_reuses_a_registered_worktree() {
    let vault = tempfile::tempdir().unwrap();
    let path = worktree_path(vault.path(), "repo", "K-1");
    std::fs::create_dir_all(&path).unwrap();
    let listing = format!(
        "worktree {}\nHEAD a\nbranch refs/heads/feat/K-1\n",
        path.display()
    );
    let runner = FakeRunner::default().rule("worktree list", 0, &listing);
    let ensured = ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert!(ensured.reused);
    assert_eq!(runner.count("worktree add"), 0);
}

/// A checkout the host prepared at the ticket path on the ticket branch is reused, not re-added.
#[test]
fn ensure_reuses_a_host_checkout_on_the_ticket_branch() {
    let vault = tempfile::tempdir().unwrap();
    let path = worktree_path(vault.path(), "repo", "K-1");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join(".git"), "gitdir: elsewhere").unwrap();
    let runner = FakeRunner::default().rule("rev-parse --abbrev-ref HEAD", 0, "feat/K-1\n");
    let ensured = ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert!(ensured.reused);
    assert_eq!(runner.count("worktree add"), 0);
}

/// A checkout at the ticket path on another branch is not taken for the ticket's.
#[test]
fn ensure_ignores_a_host_checkout_on_another_branch() {
    let vault = tempfile::tempdir().unwrap();
    let path = worktree_path(vault.path(), "repo", "K-1");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join(".git"), "gitdir: elsewhere").unwrap();
    let runner = FakeRunner::default().rule("rev-parse --abbrev-ref HEAD", 0, "master\n");
    let ensured = ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert!(!ensured.reused);
    assert_eq!(runner.count("worktree add"), 1);
}

#[test]
fn ensure_refuses_a_branch_checked_out_elsewhere_without_creating() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default().rule(
        "worktree list",
        0,
        "worktree C:/CODE/repo\nHEAD a\nbranch refs/heads/feat/K-1\n",
    );
    let error = ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap_err();
    assert_eq!(error.slug(), "branch-checked-out-elsewhere");
    assert_eq!(runner.count("worktree add"), 0);
    assert!(!worktree_path(vault.path(), "repo", "K-1").exists());
}

#[test]
fn ensure_attaches_an_existing_local_branch() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default().rule("show-ref --verify --quiet refs/heads/feat/K-1", 0, "");
    ensure(&runner, &nowhere(), vault.path(), "repo", "K-1", &[]).unwrap();
    assert_eq!(runner.count("-b feat/K-1"), 0);
    assert_eq!(runner.count("worktree add"), 1);
}

#[test]
fn ensure_rejects_an_unsafe_key() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default();
    let error = ensure(&runner, &nowhere(), vault.path(), "repo", "../x", &[]).unwrap_err();
    assert_eq!(error.slug(), "invalid-key");
    assert!(runner.calls().is_empty());
}

#[test]
fn remove_retries_every_attempt_then_reports_locked() {
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "0")
        .rule("worktree remove", 1, "");
    let sleeps = Mutex::new(0);
    let sleeper = |_: Duration| *sleeps.lock().unwrap() += 1;
    let error = remove(&runner, &sleeper, &nowhere(), Path::new("/wt"), "K-1", &[]).unwrap_err();
    assert!(matches!(
        error,
        RemoveError::Locked {
            attempts: REMOVE_ATTEMPTS,
            ..
        }
    ));
    assert_eq!(runner.count("worktree remove"), REMOVE_ATTEMPTS as usize);
    assert_eq!(*sleeps.lock().unwrap(), REMOVE_ATTEMPTS - 1);
    assert_eq!(runner.count("branch -d"), 0);
    assert_eq!(runner.count("branch -D"), 0);
}

#[test]
fn remove_treats_an_unregistered_worktree_as_stale_without_retrying() {
    let workspace = aidp_testkit::TempWorkspace::new("worktrees-stale");
    let gone = workspace.child("gone");
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "0")
        .rule("worktree remove", 128, "fatal: gone is not a working tree");
    let sleeps = Mutex::new(0);
    let sleeper = |_: Duration| *sleeps.lock().unwrap() += 1;
    remove(&runner, &sleeper, &nowhere(), &gone, "K-1", &[]).unwrap();
    assert_eq!(runner.count("worktree remove"), 1);
    assert_eq!(runner.count("worktree prune"), 1);
    assert_eq!(*sleeps.lock().unwrap(), 0);
}

#[test]
fn remove_cleans_branch_and_registration_when_clean() {
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "0");
    let removed = remove(&runner, &no_sleep, &nowhere(), Path::new("/wt"), "K-1", &[]).unwrap();
    assert_eq!(removed.salvaged_ref, None);
    assert_eq!(runner.count("branch -d feat/K-1"), 1);
    assert_eq!(runner.count("worktree prune"), 1);
}

#[test]
fn salvage_names_the_ref_with_twelve_sha_chars() {
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, " M a.rs\n")
        .rule(
            "rev-parse HEAD",
            0,
            "0123456789abcdef0123456789abcdef01234567\n",
        );
    let reference = salvage(&runner, &nowhere(), Path::new("/wt"), "K-1").unwrap();
    assert_eq!(reference.as_deref(), Some("refs/aidp-wip/K-1-0123456789ab"));
    assert_eq!(
        runner.count("commit --no-verify -m wip(K-1): sauvegarde avant suppression"),
        1
    );
    assert_eq!(runner.count("push"), 0);
}

#[test]
fn salvage_does_nothing_for_a_clean_worktree() {
    let runner = FakeRunner::default().rule("status --porcelain", 0, "!! target/\n");
    assert_eq!(
        salvage(&runner, &nowhere(), Path::new("/wt"), "K-1").unwrap(),
        None
    );
    assert_eq!(runner.count("commit"), 0);
}

#[test]
fn existing_for_branch_ignores_non_ticket_branches() {
    let vault = tempfile::tempdir().unwrap();
    let runner = FakeRunner::default();
    assert!(existing_for_branch(&runner, &nowhere(), vault.path(), "repo", "main").is_none());
}

#[test]
fn wildcard_matches_prefix_and_suffix() {
    assert!(wildcard_matches("*.json", "dev-target.json"));
    assert!(!wildcard_matches("*.json", "dev.txt"));
    assert!(wildcard_matches("a*c", "abbc"));
}

/// A path shaped `<KEY>/.worktree` yields its ticket key, any other path yields nothing.
#[test]
fn worktree_owner_returns_the_ticket_key_of_a_worktree_path() {
    let owned = Path::new("/vault/Pipelines/repo/LOC-9").join(WORKTREE_DIR);
    assert_eq!(worktree_owner(&owned), Some("LOC-9".to_string()));
    assert_eq!(
        worktree_owner(Path::new("/vault/Pipelines/repo/LOC-9")),
        None
    );
}

#[test]
fn ticket_kind_serializes_as_ticket() {
    let json = serde_json::to_value(WorkspaceKind::Ticket).unwrap();
    assert_eq!(json, "ticket");
}

#[test]
fn it_legacy_worktree_kind_still_loads() {
    let legacy = r#"{"kind":"worktree","path":"p","branch":"feat/X"}"#;
    let workspace: Workspace = serde_json::from_str(legacy).unwrap();
    assert_eq!(workspace.kind, WorkspaceKind::Ticket);
    assert_eq!(workspace.name, None);
}

#[test]
fn scratch_workspace_round_trips() {
    let workspace = Workspace {
        kind: WorkspaceKind::Scratch,
        path: PathBuf::from("p"),
        branch: Some("scratch/x".into()),
        name: Some("x".into()),
    };
    let text = serde_json::to_string(&workspace).unwrap();
    let back: Workspace = serde_json::from_str(&text).unwrap();
    assert_eq!(back, workspace);
}

#[test]
fn scratch_paths_and_branches_are_named_after_the_scratch() {
    let home = tempfile::tempdir().unwrap();
    let _env = default_root(home.path());
    let path = scratch_path(Path::new("v"), "r", "idea");
    assert!(path.ends_with("Pipelines/r/scratch-idea/.worktree"));
    assert_eq!(scratch_branch_for("idea"), "scratch/idea");
}

/// Only the directories of the providers passed in count as the daemon's own leftovers.
#[test]
fn only_owned_leftovers_follow_the_given_provider_dirs() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".agent")).unwrap();
    assert!(!only_owned_leftovers(dir.path(), &[]));
    assert!(only_owned_leftovers(dir.path(), &[".agent".to_string()]));
    std::fs::create_dir(dir.path().join(AIDP_DIR)).unwrap();
    assert!(only_owned_leftovers(dir.path(), &[".agent".to_string()]));
}

/// `AIDP_WORKTREE_ROOT` moves every worktree off the vault, and `list` follows it.
#[test]
fn worktrees_live_under_the_configured_root() {
    let vault = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let _env = EnvGuard::set(WORKTREE_ROOT_ENV_VAR, &root.path().to_string_lossy());
    let base = root.path().join("repo");
    assert_eq!(
        worktree_path(vault.path(), "repo", "K-1"),
        base.join("K-1").join(WORKTREE_DIR)
    );
    assert_eq!(
        pr_worktree_path(vault.path(), "repo", 7),
        base.join("PR-7").join(WORKTREE_DIR)
    );
    assert_eq!(
        scratch_path(vault.path(), "repo", "idea"),
        base.join("scratch-idea").join(WORKTREE_DIR)
    );
    let in_vault = vault.path().join("Pipelines").join("repo").join("K-1");
    let moved = base.join("K-3").join(WORKTREE_DIR);
    let porcelain = format!(
        "worktree {}\nHEAD bbb222\nbranch refs/heads/feat/K-1\n\n\
         worktree {}\nHEAD eee555\nbranch refs/heads/feat/K-3\n",
        in_vault.join(WORKTREE_DIR).display(),
        moved.display()
    );
    let runner = FakeRunner::default().rule("worktree list", 0, &porcelain);
    let listed = list(&runner, &nowhere(), vault.path());
    let branches: Vec<_> = listed.iter().filter_map(|e| e.branch.as_deref()).collect();
    assert_eq!(branches, ["feat/K-3"]);
    assert_eq!(worktree_owner(&listed[0].path), Some("K-3".to_string()));
}

#[test]
fn a_locked_directory_is_deleted_once_the_handle_is_released() {
    let calls = Mutex::new(0);
    let sleeps = Mutex::new(Vec::new());
    let sleeper = |delay: Duration| sleeps.lock().unwrap().push(delay);
    let delete = |_: &Path| {
        let mut n = calls.lock().unwrap();
        *n += 1;
        if *n < 3 {
            Err(std::io::Error::from_raw_os_error(32))
        } else {
            Ok(())
        }
    };
    remove_dir_with_retries(Path::new("/wt"), &sleeper, &delete).unwrap();
    assert_eq!(*calls.lock().unwrap(), 3);
    assert_eq!(
        *sleeps.lock().unwrap(),
        vec![REMOVE_RETRY_DELAY, REMOVE_RETRY_DELAY * 2]
    );
}

#[test]
fn a_directory_locked_for_good_reports_every_attempt() {
    let sleeper = |_: Duration| {};
    let delete = |_: &Path| Err(std::io::Error::from_raw_os_error(32));
    let error = remove_dir_with_retries(Path::new("/wt"), &sleeper, &delete).unwrap_err();
    assert!(matches!(
        error,
        RemoveError::Locked {
            attempts: REMOVE_ATTEMPTS,
            ..
        }
    ));
}

#[test]
fn tracked_among_returns_none_when_git_fails() {
    let runner = FakeRunner::default().rule("ls-files", 128, "");
    let candidates = vec!["local.txt".to_string()];
    assert!(tracked_among(&runner, &nowhere(), &candidates).is_none());
}

const SCRATCH_NAME: &str = "idea";
const SCRATCH_BRANCH: &str = "scratch/idea";
const FEATURE_BRANCH: &str = "feat/session-squash";
const SQUASH_OID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER_OID: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn scratch_workspace() -> Workspace {
    Workspace {
        kind: WorkspaceKind::Scratch,
        path: PathBuf::from("/wt"),
        branch: Some(SCRATCH_BRANCH.to_string()),
        name: Some(SCRATCH_NAME.to_string()),
    }
}

#[test]
fn release_scratch_accepts_squash_merged_head_via_fallback() {
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "1")
        .rule("rev-parse HEAD", 0, SQUASH_OID);
    let looked_up = Mutex::new(Vec::new());
    let merged_oid = |branch: &str| {
        looked_up.lock().unwrap().push(branch.to_string());
        Some(SQUASH_OID.to_string())
    };
    let removed = release_scratch(
        &runner,
        &no_sleep,
        &nowhere(),
        &scratch_workspace(),
        &[],
        &merged_oid,
    )
    .unwrap();
    assert_eq!(removed.salvaged_ref, None);
    assert_eq!(*looked_up.lock().unwrap(), vec![SCRATCH_BRANCH.to_string()]);
    assert_eq!(runner.count("branch -D scratch/idea"), 1);
}

#[test]
fn release_scratch_skips_merged_lookup_on_local_changes() {
    let runner = FakeRunner::default().rule("status --porcelain", 0, " M a.rs\n");
    let calls = Mutex::new(0usize);
    let merged_oid = |_: &str| {
        *calls.lock().unwrap() += 1;
        Some(SQUASH_OID.to_string())
    };
    let error = release_scratch(
        &runner,
        &no_sleep,
        &nowhere(),
        &scratch_workspace(),
        &[],
        &merged_oid,
    )
    .unwrap_err();
    assert!(matches!(
        error,
        RemoveError::Dirty {
            reason: DirtyReason::LocalChanges,
            ..
        }
    ));
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn release_scratch_skips_merged_lookup_when_clean_and_pushed() {
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "0");
    let calls = Mutex::new(0usize);
    let merged_oid = |_: &str| {
        *calls.lock().unwrap() += 1;
        Some(SQUASH_OID.to_string())
    };
    release_scratch(
        &runner,
        &no_sleep,
        &nowhere(),
        &scratch_workspace(),
        &[],
        &merged_oid,
    )
    .unwrap();
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn release_branch_worktree_refuses_when_merged_oid_differs_from_head() {
    let project = PathBuf::from("/repo");
    let path = project.join(AIDP_DIR).join("worktrees").join("wt");
    let runner = FakeRunner::default()
        .rule("status --porcelain", 0, "")
        .rule("rev-list --count", 0, "1")
        .rule("rev-parse HEAD", 0, OTHER_OID);
    let looked_up = Mutex::new(Vec::new());
    let merged_oid = |branch: &str| {
        looked_up.lock().unwrap().push(branch.to_string());
        Some(SQUASH_OID.to_string())
    };
    let error = release_branch_worktree(
        &runner,
        &no_sleep,
        &project,
        &path,
        Some(FEATURE_BRANCH),
        &[],
        &merged_oid,
    )
    .unwrap_err();
    assert!(matches!(
        error,
        RemoveError::Dirty {
            reason: DirtyReason::UnpushedCommits | DirtyReason::CommitsAhead,
            ..
        }
    ));
    assert_eq!(*looked_up.lock().unwrap(), vec![FEATURE_BRANCH.to_string()]);
    assert_eq!(runner.count("worktree remove"), 0);
}

#[test]
fn create_branch_worktree_runs_git_in_the_current_directory_for_an_empty_path() {
    let repo = tempfile::tempdir().unwrap();
    let toplevel = repo.path().to_string_lossy().to_string();
    let runner = FakeRunner::default().rule("--show-toplevel", 0, &toplevel);
    let request = WorktreeCreateRequest {
        path: String::new(),
        branch: "feat/K-1".to_string(),
        base: None,
        pr: None,
    };
    create_branch_worktree(&runner, &request, None).unwrap();
    let cwds = runner.cwds.lock().unwrap();
    assert_eq!(
        cwds[..2],
        [Some(PathBuf::from(".")), Some(PathBuf::from("."))]
    );
}

#[test]
fn an_ensure_failure_keeps_its_status_on_the_api() {
    use crate::models::enums::ApiStatus;
    use crate::models::ApiError;

    let io_error = EnsureError::Io(io::Error::other("disk"));
    for (error, expected) in [
        (
            EnsureError::BranchCheckedOutElsewhere { path: nowhere() },
            ApiStatus::Conflict,
        ),
        (EnsureError::InvalidKey("..".into()), ApiStatus::BadRequest),
        (EnsureError::Git("boom".into()), ApiStatus::Upstream),
        (io_error, ApiStatus::Io),
    ] {
        let message = error.to_string();
        let api = ApiError::from(error);
        assert_eq!(api.status, expected);
        assert_eq!(api.message, message);
    }
}

#[test]
fn release_pr_worktree_refuses_when_git_cannot_list_the_worktrees() {
    let runner = FakeRunner::default().rule("worktree list", 128, "boom");
    let error = release_pr_worktree(
        &runner,
        &nowhere(),
        &nowhere(),
        "repo",
        &[FEATURE_BRANCH.to_string()],
        &|_| None,
    )
    .unwrap_err();
    assert!(error.contains("boom"), "{error}");
}

#[test]
fn release_pr_worktree_keeps_a_worktree_whose_status_cannot_be_read() {
    let home = tempfile::tempdir().unwrap();
    let _env = default_root(home.path());
    let vault = PathBuf::from("/v");
    let path = pr_worktree_path(&vault, "repo", 7);
    let listing = format!(
        "worktree {}\nHEAD aaa\nbranch refs/heads/{FEATURE_BRANCH}\n",
        path.display()
    );
    let runner = FakeRunner::default()
        .rule("worktree list", 0, &listing)
        .rule("status --porcelain", 128, "boom")
        .rule("rev-list --count", 0, "0");
    let error = release_pr_worktree(
        &runner,
        &nowhere(),
        &vault,
        "repo",
        &[FEATURE_BRANCH.to_string()],
        &|_| None,
    )
    .unwrap_err();
    assert!(error.contains("boom"), "{error}");
    assert_eq!(runner.count("checkout --detach"), 0);
}
