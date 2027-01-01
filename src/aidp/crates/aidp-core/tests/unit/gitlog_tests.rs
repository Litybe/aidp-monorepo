#[test]
fn validate_base_sha_refuses_non_hex() {
    for bad in ["--output=x", "HEAD", ""] {
        let err = super::validate_base_sha(bad).unwrap_err();
        assert!(err.contains(&format!("{bad:?}")), "{err}");
    }
    assert!(super::validate_base_sha("abcdef1").is_ok());
    assert!(super::validate_base_sha(&"a1".repeat(20)).is_ok());
}

#[test]
fn changed_refuses_option_like_base() {
    let started = |_: &std::path::Path, _: &[&str]| -> Result<String, super::ToolError> {
        panic!("git must not run")
    };
    assert!(super::changed_with(std::path::Path::new("."), "--output=x", started).is_err());
}

/// A wholly untracked folder is listed file by file, as the committed diff lists it once the files are committed.
#[test]
fn changed_lists_the_files_of_an_untracked_folder() {
    fn capture(_: &std::path::Path, args: &[&str]) -> Result<String, super::ToolError> {
        Ok(match args.first() {
            Some(&"status") if args.contains(&"--untracked-files=all") => {
                "?? feature/a.cs\0?? feature/été.cs\0".to_string()
            }
            Some(&"status") => "?? feature/\0".to_string(),
            _ => String::new(),
        })
    }
    let changed = super::changed_with(std::path::Path::new("."), "abcdef1", capture).unwrap();
    assert_eq!(
        changed,
        vec!["feature/a.cs".to_string(), "feature/été.cs".to_string()]
    );
}

use super::*;
use crate::fake_ports::FakeRunner;
use crate::git::{Git, GitRunner};
use aidp_testkit::TempWorkspace;

const MAIN_BRANCH: &str = "main";
const SEED_FILE: &str = "a.txt";

fn fixture_raw() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/gitlog/log-name-only.txt"
    );
    std::fs::read_to_string(path).expect("gitlog fixture must exist")
}

fn tmp_repo(label: &str, files: &[(&str, &str)]) -> (TempWorkspace, FakeRunner) {
    let ws = TempWorkspace::new(label);
    let runner = FakeRunner::default();
    runner.0.seed(ws.path(), None, MAIN_BRANCH, files);
    (ws, runner)
}

fn commit_all(runner: &FakeRunner, dir: &std::path::Path, message: &str) {
    runner.0.run(dir, &["add"]).unwrap();
    runner.0.run(dir, &["commit", "-m", message]).unwrap();
}

// --- pure: parse_log -----------------------------------------------

#[test]
fn parse_log_handles_multiple_separated_commits() {
    let raw = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\u{1f}feat: add thing\u{1f}2026-01-01T00:00:00Z\nsrc/a.rs\nsrc/b.rs\n\nbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\u{1f}fix: fix thing\u{1f}2026-01-02T00:00:00Z\nsrc/a.rs\n";
    let commits = parse_log(raw);
    assert_eq!(commits.len(), 2);
    assert_eq!(commits[0].sha, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    assert_eq!(commits[0].subject, "feat: add thing");
    assert_eq!(commits[0].files.len(), 2);
    assert!(commits[0].files.contains("src/a.rs"));
    assert_eq!(commits[1].files.len(), 1);
}

#[test]
fn parse_log_handles_a_commit_with_no_files() {
    let raw =
        "cccccccccccccccccccccccccccccccccccccccc\u{1f}chore: empty\u{1f}2026-01-03T00:00:00Z\n";
    let commits = parse_log(raw);
    assert_eq!(commits.len(), 1);
    assert!(commits[0].files.is_empty());
}

#[test]
fn parse_log_on_empty_input_is_empty() {
    assert!(parse_log("").is_empty());
    assert!(parse_log("\n\n\n").is_empty());
}

// --- pure: verdicts, driven by the committed fixture ----------------
//
// The fixture encodes four scenarios (see tests/fixtures/gitlog/README
// section in the file header comment): an exact revert, a hotfix at 60%
// overlap (triggers), one at 30% (does not, threshold 0.5), and a fix
// commit more than 20 commits later than its target (out of window, does
// not trigger regardless of overlap).

#[test]
fn it_verdicts_detects_an_exact_revert() {
    let commits = parse_log(&fixture_raw());
    let v = verdicts(&commits, 20, 0.5);
    let target = commits
        .iter()
        .find(|c| c.subject == "feat: add experimental cache layer")
        .expect("revert target present in fixture");
    match &v[&target.sha] {
        Verdict::Reverted { by } => {
            let reverter = commits.iter().find(|c| &c.sha == by).unwrap();
            assert_eq!(
                reverter.subject,
                "Revert \"feat: add experimental cache layer\""
            );
        }
        other => panic!("expected Reverted, got {other:?}"),
    }
}

#[test]
fn it_verdicts_detects_a_hotfix_at_60_percent_overlap() {
    let commits = parse_log(&fixture_raw());
    let v = verdicts(&commits, 20, 0.5);
    let target = commits
        .iter()
        .find(|c| c.subject == "feat: add rate limiter for auth service")
        .expect("60% hotfix target present in fixture");
    match &v[&target.sha] {
        Verdict::Hotfixed { overlap, .. } => {
            assert!(
                (*overlap - 0.6).abs() < 0.01,
                "expected ~0.6 overlap, got {overlap}"
            );
        }
        other => panic!("expected Hotfixed, got {other:?}"),
    }
}

#[test]
fn it_verdicts_does_not_trigger_a_hotfix_at_30_percent_overlap() {
    let commits = parse_log(&fixture_raw());
    let v = verdicts(&commits, 20, 0.5);
    let target = commits
        .iter()
        .find(|c| c.subject == "feat: add pagination to reports API")
        .expect("30% hotfix target present in fixture");
    assert!(
        matches!(v[&target.sha], Verdict::Success),
        "a 30% overlap must not clear a 0.5 threshold: {:?}",
        v[&target.sha]
    );
}

#[test]
fn it_verdicts_ignores_a_fix_outside_the_window() {
    let commits = parse_log(&fixture_raw());
    let v = verdicts(&commits, 20, 0.5);
    let target = commits
        .iter()
        .find(|c| c.subject == "feat: add outcome scoring for D scenario")
        .expect("out-of-window target present in fixture");
    assert!(
        matches!(v[&target.sha], Verdict::Success),
        "a fix more than `window` commits later must not count: {:?}",
        v[&target.sha]
    );
}

// --- through the port, over the in-memory git ------------------------

#[test]
fn it_head_and_branch_and_log_round_trip_on_a_repo() {
    let (ws, runner) = tmp_repo("roundtrip", &[]);
    let git = GitRunner(&runner);
    let dir = ws.path();
    std::fs::write(dir.join(SEED_FILE), "hello").unwrap();
    commit_all(&runner, dir, "feat: first commit");

    let sha = git
        .head(dir)
        .expect("HEAD must resolve on a repo with a commit");
    assert_eq!(sha.len(), 40);

    let b = git.branch(dir).expect("branch must resolve");
    assert!(!b.is_empty());

    let commits = git.log(dir, 10, None).expect("log must succeed on a repo");
    assert_eq!(commits.len(), 2, "the seeded commit and ours");
    assert_eq!(commits[0].sha, sha);
    assert_eq!(commits[0].subject, "feat: first commit");
    assert!(commits[0].files.contains(SEED_FILE));
}

#[test]
fn head_is_none_outside_a_repository() {
    let ws = TempWorkspace::new("norepo");
    let runner = FakeRunner::default();
    let git = GitRunner(&runner);
    assert!(git.head(ws.path()).is_none());
    assert!(git.changed(ws.path(), "HEAD").is_err());
}

#[test]
fn it_changed_combines_committed_diff_and_working_tree_status() {
    let (ws, runner) = tmp_repo("changed", &[("base.txt", "base")]);
    let git = GitRunner(&runner);
    let dir = ws.path();
    let base = git.head(dir).unwrap();

    // A committed follow-up change...
    std::fs::write(dir.join("committed.txt"), "x").unwrap();
    commit_all(&runner, dir, "feat: committed change");

    // ...plus an uncommitted one sitting in the working tree.
    std::fs::write(dir.join("dirty.txt"), "y").unwrap();

    let changed_files = git.changed(dir, &base).unwrap();
    assert!(changed_files.contains(&"committed.txt".to_string()));
    assert!(changed_files.contains(&"dirty.txt".to_string()));
}

/// Regression: an unstaged-only first status line starts with a space (`" M aaa.txt"`); a
/// blanket `.trim()` of the capture ate it and produced a truncated second entry.
#[test]
fn it_changed_does_not_corrupt_the_alphabetically_first_status_line() {
    let (ws, runner) = tmp_repo("no-corrupt", &[("aaa.txt", "one"), ("zzz.txt", "two")]);
    let git = GitRunner(&runner);
    let dir = ws.path();
    let base = git.head(dir).unwrap();

    std::fs::write(dir.join("aaa.txt"), "one-changed").unwrap();
    std::fs::write(dir.join("zzz.txt"), "two-changed").unwrap();

    let changed_files = git.changed(dir, &base).unwrap();
    assert!(
        changed_files.contains(&"aaa.txt".to_string()),
        "the alphabetically-first changed file must survive whole: {changed_files:?}"
    );
    assert!(changed_files.contains(&"zzz.txt".to_string()));
    assert!(
        !changed_files.iter().any(|p| p.len() < "aaa.txt".len()),
        "no entry should ever be shorter than the shortest real path — a \
         truncated entry means the leading status column leaked into the \
         filename: {changed_files:?}"
    );
}
