use super::*;
use aidp_core::domain_error::DomainError;

const PULL_REQUEST: &str = include_str!("fixtures/pr_policy/pull_request.json");
const FILES: &str = include_str!("fixtures/pr_policy/files.jsonl");
const AUTHOR: &str = "ana-acme";
const APPROVER: &str = "ben-acme";
const BOT: &str = "dependabot";

fn pull_request() -> Value {
    serde_json::from_str(PULL_REQUEST).expect("fixture parses")
}

fn facts(payload: &Value) -> Result<PullRequestFacts, IntegrationError> {
    let pull_request = WirePullRequest::deserialize(payload).unwrap_or_default();
    facts_of(&pull_request, Vec::new())
}

fn file(path: &str, change: FileChange) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        change,
    }
}

#[test]
fn a_renamed_file_is_removed_from_its_old_path_and_added_to_its_new_one() {
    let files = changed_files(FILES).expect("listing parses");
    assert_eq!(
        files,
        vec![
            file("src/a.rs", FileChange::Modified),
            file("src/new.rs", FileChange::Added),
            file("docs/old.md", FileChange::Removed),
            file(".github/moved.md", FileChange::Removed),
            file("docs/moved.md", FileChange::Added),
            file("src/copy.rs", FileChange::Added),
        ]
    );
}

#[test]
fn a_listing_too_large_to_evaluate_is_refused() {
    let listing = "{\"path\":\"a\",\"status\":\"modified\"}\n".repeat(MAX_FILES);
    assert!(matches!(
        changed_files(&listing),
        Err(IntegrationError::Domain(DomainError::Conflict(message))) if message == TOO_MANY_FILES
    ));
}

#[test]
fn reads_authors_once_each_and_the_opener() {
    let facts = facts(&pull_request()).expect("facts");
    assert_eq!(facts.opened_by, PolicyAccount::new(AUTHOR, false));
    assert_eq!(
        facts.authors,
        vec![
            PolicyAccount::new(AUTHOR, false),
            PolicyAccount::new(BOT, true)
        ]
    );
    assert_eq!(facts.base, "main");
    assert_eq!(facts.diff_lines, 42);
    assert!(facts.classifiers.is_empty());
}

#[test]
fn only_an_approval_of_the_head_commit_by_an_account_that_can_push_counts() {
    let facts = facts(&pull_request()).expect("facts");
    assert_eq!(
        facts.approved_by,
        vec![
            PolicyAccount::new(APPROVER, false),
            PolicyAccount::new("claude", true)
        ]
    );
}

#[test]
fn more_commits_than_one_page_are_refused() {
    let mut payload = pull_request();
    payload["commits"]["totalCount"] = Value::from(MAX_COMMITS + 1);
    assert!(matches!(
        facts(&payload),
        Err(IntegrationError::Domain(DomainError::Conflict(message))) if message == TOO_MANY_COMMITS
    ));
    payload["commits"] = Value::Null;
    assert!(facts(&payload).is_err());
}

#[test]
fn only_a_404_means_the_policy_file_is_absent() {
    assert!(gh_says_http_404(
        "gh api contents (policy file): gh: Not Found (HTTP 404)"
    ));
    assert!(!gh_says_http_404(
        "gh api contents (policy file): gh: Bad credentials (HTTP 401)"
    ));
    assert!(!gh_says_http_404(
        "gh api contents (policy file): connection reset"
    ));
}
