use super::*;

#[test]
fn linked_worktree_is_a_git_dir_apart_from_the_common_one() {
    assert!(!is_linked_worktree("C:/r/.git", "C:\\r\\.git"));
    assert!(is_linked_worktree("C:/r/.git/worktrees/w", "C:/r/.git"));
}

use aidp_core::host_runner::{install, RunnerGuard};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::{FakeGit, TempWorkspace};
use std::process::Output;
use std::sync::Arc;

/// A repository on `main` holding `files`, answered from memory for as long as the guard lives.
fn tmp_repo(label: &str, files: &[(&str, &str)]) -> (TempWorkspace, RunnerGuard) {
    let (workspace, git) = tmp_repo_with_git(label, files);
    (workspace, install(git))
}

fn tmp_repo_with_git(label: &str, files: &[(&str, &str)]) -> (TempWorkspace, Arc<FakeGit>) {
    let workspace = TempWorkspace::new(&format!("changes-{label}"));
    let git = Arc::new(FakeGit::new());
    git.seed(workspace.path(), None, "main", files);
    (workspace, git)
}

/// A git that reports one committed rename with a one-line change.
struct RenameRunner {
    patch: &'static str,
}

impl ProcessRunner for RenameRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        let line = spec.args.join(" ");
        let stdout = if line.contains("--numstat") {
            "1\t1\t\0old.rs\0new.rs\0"
        } else if line.contains("--name-status") {
            "R050\0old.rs\0new.rs\0"
        } else if line.contains("--src-prefix") {
            self.patch
        } else {
            ""
        };
        Ok(Output {
            status: std::process::ExitStatus::default(),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

// --- pure: parse_numstat ----------------------------------------------

#[test]
fn numstat_reads_full_paths_exact_counts_binaries_and_renames() {
    let raw = "500\t3\tsrc/a/very/long/été.rs\0-\t-\timg.png\x000\t0\t\0old.rs\0new.rs\0";
    assert_eq!(
        parse_numstat(raw),
        [
            ("src/a/very/long/été.rs".to_string(), 500, 3),
            ("img.png".to_string(), 0, 0),
            ("new.rs".to_string(), 0, 0),
        ]
    );
}

#[test]
fn a_new_folder_is_listed_with_its_files() {
    let (workspace, _git) = tmp_repo("new-folder", &[("tracked.rs", "one\n")]);
    std::fs::create_dir_all(workspace.path().join("new")).unwrap();
    std::fs::write(workspace.path().join("new/a.rs"), "a\n").unwrap();
    let paths: Vec<String> = status(workspace.path())
        .into_iter()
        .map(|f| f.path)
        .collect();
    assert_eq!(paths, ["new/a.rs"]);
}

// --- pure: merge --------------------------------------------------------

#[test]
fn merge_fills_stats_keeps_untracked_and_surfaces_stat_only() {
    let status = vec![
        ChangedFile {
            path: "a.rs".to_string(),
            status: " M".to_string(),
            orig_path: None,
            insertions: None,
            deletions: None,
        },
        ChangedFile {
            path: "untracked.rs".to_string(),
            status: "??".to_string(),
            orig_path: None,
            insertions: None,
            deletions: None,
        },
    ];
    let stat = vec![
        ("a.rs".to_string(), 3, 1),
        ("committed_clean.rs".to_string(), 5, 2),
    ];
    let merged = merge(status, stat);
    assert_eq!(merged.len(), 3);
    let a = merged.iter().find(|f| f.path == "a.rs").unwrap();
    assert_eq!(a.insertions, Some(3));
    assert_eq!(a.deletions, Some(1));
    let untracked = merged.iter().find(|f| f.path == "untracked.rs").unwrap();
    assert_eq!(untracked.status, "??");
    assert!(untracked.insertions.is_none());
    let committed = merged
        .iter()
        .find(|f| f.path == "committed_clean.rs")
        .unwrap();
    assert_eq!(committed.status, "  ");
    assert_eq!(committed.insertions, Some(5));
    assert_eq!(committed.deletions, Some(2));
}

// --- pure: pr_view_args ---------------------------------------------------

#[test]
fn pr_view_args_targets_the_named_branch_without_checking_it_out() {
    assert_eq!(
        pr_view_args(None),
        vec!["pr", "view", "--json", PR_JSON_FIELDS]
    );
    assert_eq!(
        pr_view_args(Some("feat/lot-9a")),
        vec!["pr", "view", "feat/lot-9a", "--json", PR_JSON_FIELDS]
    );
}

#[test]
fn a_gh_failure_is_not_read_as_a_branch_without_a_pr() {
    let cwd = Path::new(".");
    {
        let none =
            ScriptedRunner::new().fail("pr view", "no pull requests found for branch \"feat/x\"");
        let _runner = install(none.runner());
        assert!(matches!(pr_for_branch(cwd, "feat/x"), Ok(None)));
    }
    let refused = ScriptedRunner::new().fail("pr view", "HTTP 401: Bad credentials");
    let _runner = install(refused.runner());
    assert!(pr_for_branch(cwd, "feat/x").is_err());
}

// --- serde round-trip ----------------------------------------------------

#[test]
fn changed_file_serde_round_trip_is_camel_case_and_omits_none() {
    let f = ChangedFile {
        path: "a.rs".to_string(),
        status: " M".to_string(),
        orig_path: None,
        insertions: Some(3),
        deletions: None,
    };
    let json = serde_json::to_value(&f).unwrap();
    assert_eq!(json["path"], "a.rs");
    assert_eq!(json["status"], " M");
    assert!(json.get("origPath").is_none());
    assert_eq!(json["insertions"], 3);
    assert!(json.get("deletions").is_none());

    let back: ChangedFile = serde_json::from_value(json).unwrap();
    assert_eq!(back.path, "a.rs");
    assert_eq!(back.insertions, Some(3));
    assert!(back.deletions.is_none());
}

// --- impure: against an in-memory repository ------------------------------

#[test]
fn it_impure_functions_round_trip_on_a_repository_and_degrade_outside_one() {
    let (_ws, _git) = tmp_repo("roundtrip", &[("tracked.rs", "one\n")]);
    let dir = _ws.path();

    let sha = head(dir).expect("HEAD must resolve on a repo with a commit");
    assert_eq!(sha.len(), 40);
    assert!(current_branch(dir).is_some());
    assert!(sha_exists(dir, &sha));
    assert!(!sha_exists(dir, "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef"));

    // Modify the tracked file and add an untracked one.
    std::fs::write(dir.join("tracked.rs"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("untracked.rs"), "new\n").unwrap();

    let files = status(dir);
    assert!(files
        .iter()
        .any(|f| f.path == "tracked.rs" && f.status == " M"));
    assert!(files
        .iter()
        .any(|f| f.path == "untracked.rs" && f.status == "??"));
    assert_eq!(changed_count(dir), files.len());

    // diff_stat against the real base sha succeeds; against a fabricated
    // sha it degrades to None.
    assert!(diff_stat(dir, &sha).is_some());
    assert!(diff_stat(dir, "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef").is_none());

    // Outside a git repository entirely, everything degrades.
    let _norepo = TempWorkspace::new("changes-norepo");
    let norepo = _norepo.path();
    assert!(head(norepo).is_none());
    assert!(current_branch(norepo).is_none());
    assert!(status(norepo).is_empty());
    assert!(diff_stat(norepo, "HEAD").is_none());
    assert_eq!(changed_count(norepo), 0);
    assert!(!sha_exists(norepo, "HEAD"));
}

// --- build_response ------------------------------------------------------

#[test]
fn it_build_response_omits_base_sha_missing_when_no_start_sha() {
    let (_ws, _git) = tmp_repo("build-response-no-start-sha", &[]);
    let dir = _ws.path();
    let value = build_response(dir, "sess-1", &dir.display().to_string(), None, false);
    assert!(value.get("baseShaMissing").is_none());
    assert!(value.get("startSha").is_none());
}

#[test]
fn it_build_response_sets_base_sha_missing_when_start_sha_does_not_resolve() {
    let (_ws, _git) = tmp_repo("build-response-stale-sha", &[("tracked.rs", "one\n")]);
    let dir = _ws.path();
    let stale = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef";
    let value = build_response(
        dir,
        "sess-2",
        &dir.display().to_string(),
        Some(stale),
        false,
    );
    assert_eq!(value["baseShaMissing"], true);
    assert_eq!(value["startSha"], stale);
}

#[test]
fn it_build_response_merges_diff_and_sums_insertions_deletions_for_a_resolved_sha() {
    let (_ws, _git) = tmp_repo("build-response-resolved-sha", &[("tracked.rs", "one\n")]);
    let dir = _ws.path();
    let sha = head(dir).unwrap();

    std::fs::write(dir.join("tracked.rs"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.join("untracked.rs"), "new\n").unwrap();

    let value = build_response(dir, "sess-3", &dir.display().to_string(), Some(&sha), false);
    assert!(value.get("baseShaMissing").is_none());
    assert_eq!(value["startSha"], sha);
    let files = value["files"].as_array().unwrap();
    assert!(files.iter().any(|f| f["path"] == "tracked.rs"));
    assert!(files.iter().any(|f| f["path"] == "untracked.rs"));
    assert!(value["insertions"].as_u64().unwrap() >= 2);
}

#[test]
fn it_file_diff_rejects_dangerous_values() {
    let (_ws, _git) = tmp_repo("filediff-reject", &[]);
    let dir = _ws.path();
    assert!(file_diff(dir, "HEAD", "../escape.rs").is_none());
    assert!(file_diff(dir, "HEAD", "/abs/path.rs").is_none());
    assert!(file_diff(dir, "HEAD", "with\0nul").is_none());
    assert!(file_diff(dir, "HEAD", "").is_none());
}

#[test]
fn a_name_with_three_dots_keeps_its_diff() {
    let (workspace, _git) = tmp_repo("dots", &[("tracked.rs", "one\n")]);
    let dir = workspace.path();
    std::fs::write(dir.join("[...slug].tsx"), "page\n").unwrap();
    let diff = build_structured_diff(dir, None);
    assert_eq!(diff.files[0].path, "[...slug].tsx");
    assert_eq!(diff.files[0].hunks[0].lines[0].text, "page");
}

#[test]
fn a_committed_file_has_a_status() {
    let (workspace, git) = tmp_repo_with_git("committed", &[("tracked.rs", "one\n")]);
    let _installed = install(git.clone());
    let dir = workspace.path();
    let base = head(dir).unwrap();
    std::fs::write(dir.join("added.rs"), "new\n").unwrap();
    git.run(dir, &["add", "added.rs"]).unwrap();
    git.run(dir, &["commit", "-m", "add"]).unwrap();
    let diff = build_structured_diff(dir, Some(&base));
    assert_eq!(diff.files.len(), 1);
    assert_eq!(diff.files[0].status, "A");
}

#[test]
fn a_committed_rename_shows_its_change_only() {
    let patch = "diff --git a/old.rs b/new.rs\nrename from old.rs\nrename to new.rs\n\
                 --- a/old.rs\n+++ b/new.rs\n@@ -1 +1 @@\n-a\n+b\n";
    let _runner = install(Arc::new(RenameRunner { patch }));
    let diff = build_structured_diff(Path::new("."), Some("base"));
    assert_eq!(diff.files[0].status, "R");
    assert_eq!(diff.files[0].previous_path.as_deref(), Some("old.rs"));
    assert_eq!(diff.files[0].hunks[0].lines.len(), 2);
}

#[test]
fn an_oversized_diff_is_cut_and_says_so() {
    let (workspace, _git) = tmp_repo("limits", &[("tracked.rs", "one\n")]);
    let dir = workspace.path();
    let big = "x\n".repeat(MAX_FILE_DIFF_BYTES);
    std::fs::write(dir.join("000-big.rs"), &big).unwrap();
    for index in 0..MAX_DIFF_FILES {
        std::fs::write(dir.join(format!("f{index:03}.rs")), "a\n").unwrap();
    }
    let diff = build_structured_diff(dir, None);
    assert!(diff.has_more);
    assert_eq!(diff.files.len(), MAX_DIFF_FILES);
    assert!(diff.files[0].too_large);
    assert!(diff.files[0].hunks.is_empty());
    assert_eq!(diff.files[0].additions as usize, MAX_FILE_DIFF_BYTES);
}

#[test]
fn it_build_structured_diff_parses_hunks_from_repo() {
    let (_ws, _git) = tmp_repo("structured-diff", &[("a.rs", "let a = 1;\n")]);
    let dir = _ws.path();
    let sha = head(dir).unwrap();
    std::fs::write(dir.join("a.rs"), "let a = 2;\nlet b = 3;\n").unwrap();
    let diff = build_structured_diff(dir, Some(&sha));
    assert_eq!(diff.files.len(), 1);
    assert_eq!(diff.files[0].path, "a.rs");
    assert!(!diff.files[0].hunks.is_empty());
    assert!(diff.commit_sha.is_some());
}
