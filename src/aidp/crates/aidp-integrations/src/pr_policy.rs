//! Gathers what the approvals policy of a pull request reads: its files, authors, approvals and
//! base, and the policy file of the default branch (never the one the pull request brings).

use crate::gh::{gh_stdout, repo_slug};
use crate::models::constants::pr_policy::{
    ADDITIONS_KEY, AI_REVIEWER_CONFIG_KEY, API_COMMAND, AUTHOR_KEY, BASE_KEY, BOT_TYPENAME,
    COMMITS_NODES_POINTER, COMMITS_TOTAL_POINTER, COMMIT_AUTHORS_POINTER, DEFAULT_BRANCH_POINTER,
    DELETIONS_KEY, FACTS_LABEL, FACTS_QUERY, FILES_JQ, FILES_LABEL, FILE_PATH_KEY,
    FILE_PREVIOUS_KEY, FILE_STATUS_KEY, GRAPHQL_COMMAND, HEADER_FLAG, HEAD_SHA_KEY, JQ_FLAG,
    LOGIN_KEY, MAX_COMMITS, MAX_FILES, MISSING_PULL_REQUEST, NAME_FIELD, NOT_FOUND_MARKER,
    NO_REPOSITORY, NUMBER_FIELD, OWNER_FIELD, PAGINATE_FLAG, POLICY_LABEL, PULL_REQUEST_KEY,
    QUERY_FIELD, RAW_ACCEPT_HEADER, REPOSITORY_POINTER, REVIEWS_NODES_POINTER, REVIEW_APPROVED,
    REVIEW_CAN_PUSH_KEY, REVIEW_COMMIT_POINTER, REVIEW_STATE_KEY, STATUS_ADDED, STATUS_COPIED,
    STATUS_REMOVED, STRING_FIELD, TOO_MANY_COMMITS, TOO_MANY_FILES, TYPED_FIELD, TYPENAME_KEY,
    USER_KEY,
};
use crate::models::constants::squad::{CONFIG_FILE_DIR, CONFIG_FILE_NAME};
use crate::models::pr_policy_inputs::PrPolicyInputs;
use crate::IntegrationError;
use aidp_flows::models::constants::ai_reviewer::LEGACY_POLICY_FILE_NAMES;
use aidp_flows::models::constants::policy::POLICY_FILE_NAMES;
use aidp_flows::models::enums::FileChange;
use aidp_flows::models::{AiReviewer, ChangedFile, PolicyAccount, PullRequestFacts};
use serde_json::Value;
use std::path::Path;

fn upstream(error: impl ToString) -> IntegrationError {
    IntegrationError::Upstream(error.to_string())
}

fn text_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn nodes<'a>(value: &'a Value, pointer: &str) -> impl Iterator<Item = &'a Value> {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The account of an `author` or `user` node; a deleted or unlinked account is nobody.
fn account(node: &Value) -> Option<PolicyAccount> {
    let login = text_at(node, LOGIN_KEY);
    (!login.is_empty())
        .then(|| PolicyAccount::new(login, text_at(node, TYPENAME_KEY) == BOT_TYPENAME))
}

fn push_distinct(accounts: &mut Vec<PolicyAccount>, found: Option<PolicyAccount>) {
    if let Some(candidate) = found {
        if !accounts.iter().any(|known| known.is(&candidate)) {
            accounts.push(candidate);
        }
    }
}

/// The files of the `gh api pulls/<n>/files` listing, one JSON object per line. A renamed file
/// is the removal of its old path and the addition of its new one.
pub fn changed_files(listing: &str) -> Result<Vec<ChangedFile>, IntegrationError> {
    let mut files = Vec::new();
    for line in listing.lines().filter(|line| !line.trim().is_empty()) {
        let entry: Value = serde_json::from_str(line).map_err(upstream)?;
        let status = text_at(&entry, FILE_STATUS_KEY);
        let previous = text_at(&entry, FILE_PREVIOUS_KEY);
        let renamed = !previous.is_empty() && status != STATUS_COPIED;
        if renamed {
            files.push(ChangedFile {
                path: previous.to_string(),
                change: FileChange::Removed,
            });
        }
        let change = match status {
            STATUS_REMOVED => FileChange::Removed,
            STATUS_ADDED | STATUS_COPIED => FileChange::Added,
            _ if renamed => FileChange::Added,
            _ => FileChange::Modified,
        };
        files.push(ChangedFile {
            path: text_at(&entry, FILE_PATH_KEY).to_string(),
            change,
        });
    }
    if files.len() >= MAX_FILES {
        return Err(IntegrationError::Conflict(TOO_MANY_FILES.to_string()));
    }
    Ok(files)
}

/// The facts of the `pullRequest` node of the facts query. An approval counts when it is on the
/// head commit and comes from an account that can push.
pub fn facts_of(
    pull_request: &Value,
    files: Vec<ChangedFile>,
) -> Result<PullRequestFacts, IntegrationError> {
    let total = pull_request
        .pointer(COMMITS_TOTAL_POINTER)
        .and_then(Value::as_u64);
    if total.is_none_or(|count| count > MAX_COMMITS) {
        return Err(IntegrationError::Conflict(TOO_MANY_COMMITS.to_string()));
    }
    let opened_by = pull_request
        .get(AUTHOR_KEY)
        .and_then(account)
        .unwrap_or_default();
    let mut authors = Vec::new();
    push_distinct(
        &mut authors,
        Some(opened_by.clone()).filter(|opener| !opener.login.is_empty()),
    );
    for commit in nodes(pull_request, COMMITS_NODES_POINTER) {
        for author in nodes(commit, COMMIT_AUTHORS_POINTER) {
            push_distinct(&mut authors, author.get(USER_KEY).and_then(account));
        }
    }
    let head_sha = text_at(pull_request, HEAD_SHA_KEY);
    let mut approved_by = Vec::new();
    for review in nodes(pull_request, REVIEWS_NODES_POINTER) {
        let counts = text_at(review, REVIEW_STATE_KEY) == REVIEW_APPROVED
            && review.get(REVIEW_CAN_PUSH_KEY).and_then(Value::as_bool) == Some(true)
            && review
                .pointer(REVIEW_COMMIT_POINTER)
                .and_then(Value::as_str)
                == Some(head_sha);
        if counts {
            push_distinct(&mut approved_by, review.get(AUTHOR_KEY).and_then(account));
        }
    }
    let lines = |key: &str| {
        pull_request
            .get(key)
            .and_then(Value::as_u64)
            .unwrap_or_default()
    };
    Ok(PullRequestFacts {
        files,
        diff_lines: lines(ADDITIONS_KEY) + lines(DELETIONS_KEY),
        authors,
        opened_by,
        approved_by,
        base: text_at(pull_request, BASE_KEY).to_string(),
        classifiers: Default::default(),
    })
}

fn fetch_repository(owner: &str, name: &str, number: u64) -> Result<Value, IntegrationError> {
    let query_arg = format!("{QUERY_FIELD}{FACTS_QUERY}");
    let owner_arg = format!("{OWNER_FIELD}{owner}");
    let name_arg = format!("{NAME_FIELD}{name}");
    let number_arg = format!("{NUMBER_FIELD}{number}");
    let body = gh_stdout(
        FACTS_LABEL,
        &[
            API_COMMAND,
            GRAPHQL_COMMAND,
            STRING_FIELD,
            &query_arg,
            STRING_FIELD,
            &owner_arg,
            STRING_FIELD,
            &name_arg,
            TYPED_FIELD,
            &number_arg,
        ],
    )
    .map_err(upstream)?;
    let parsed: Value = serde_json::from_str(&body).map_err(upstream)?;
    parsed
        .pointer(REPOSITORY_POINTER)
        .filter(|repository| {
            repository
                .get(PULL_REQUEST_KEY)
                .is_some_and(Value::is_object)
        })
        .cloned()
        .ok_or_else(|| IntegrationError::NotFound(MISSING_PULL_REQUEST.to_string()))
}

/// True when a `gh api` failure says the file does not exist, as opposed to an unreadable one.
fn is_not_found(message: &str) -> bool {
    message.contains(NOT_FOUND_MARKER)
}

/// Reads the first of `names` that exists on `branch`.
fn first_policy(
    slug: &str,
    branch: &str,
    names: &[&'static str],
) -> Result<Option<(&'static str, String)>, IntegrationError> {
    for path in names {
        let endpoint = format!("repos/{slug}/contents/{path}?ref={branch}");
        match gh_stdout(
            POLICY_LABEL,
            &[API_COMMAND, HEADER_FLAG, RAW_ACCEPT_HEADER, &endpoint],
        ) {
            Ok(text) => return Ok(Some((path, text))),
            Err(error) if is_not_found(&error.to_string()) => {}
            Err(error) => return Err(upstream(error)),
        }
    }
    Ok(None)
}

/// Reads the policy file of `branch`: the neutral names first, then the legacy ones. When both
/// exist the neutral file wins and a warning says so.
fn fetch_policy(slug: &str, branch: &str) -> Result<Option<(String, String)>, IntegrationError> {
    if let Some((path, text)) = first_policy(slug, branch, &POLICY_FILE_NAMES)? {
        if let Some((ignored, _)) = first_policy(slug, branch, &LEGACY_POLICY_FILE_NAMES)? {
            tracing::warn!(
                "{path} and {ignored} both exist: {path} is used and {ignored} is ignored"
            );
        }
        return Ok(Some((path.to_string(), text)));
    }
    Ok(first_policy(slug, branch, &LEGACY_POLICY_FILE_NAMES)?
        .map(|(path, text)| (path.to_string(), text)))
}

/// The AI reviewer of the current user: the `ai_reviewer` key of `~/.aidp/config.json`,
/// the default reviewer when it is absent.
pub fn load_ai_reviewer() -> AiReviewer {
    aidp_core::vault::home_dir()
        .map(|home| load_ai_reviewer_from(&home.join(CONFIG_FILE_DIR).join(CONFIG_FILE_NAME)))
        .unwrap_or_default()
}

/// The AI reviewer stored in `path`; the default when the file or key is missing or malformed.
pub fn load_ai_reviewer_from(path: &Path) -> AiReviewer {
    aidp_core::text::read_text_file(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|root| root.get(AI_REVIEWER_CONFIG_KEY).cloned())
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

/// Everything the approvals policy of pull request `pr` is evaluated from.
pub fn pr_policy_inputs(pr: u64, repo: Option<&str>) -> Result<PrPolicyInputs, IntegrationError> {
    let slug =
        repo_slug(repo).ok_or_else(|| IntegrationError::NotFound(NO_REPOSITORY.to_string()))?;
    let (owner, name) = slug
        .split_once('/')
        .ok_or_else(|| IntegrationError::NotFound(NO_REPOSITORY.to_string()))?;
    let repository = fetch_repository(owner, name, pr)?;
    let pull_request = &repository[PULL_REQUEST_KEY];
    let endpoint = format!("repos/{slug}/pulls/{pr}/files");
    let listing = gh_stdout(
        FILES_LABEL,
        &[API_COMMAND, PAGINATE_FLAG, &endpoint, JQ_FLAG, FILES_JQ],
    )
    .map_err(upstream)?;
    let facts = facts_of(pull_request, changed_files(&listing)?)?;
    let default_branch = repository
        .pointer(DEFAULT_BRANCH_POINTER)
        .and_then(Value::as_str)
        .unwrap_or_default();
    let policy = fetch_policy(&slug, default_branch)?;
    Ok(PrPolicyInputs {
        facts,
        head_sha: text_at(pull_request, HEAD_SHA_KEY).to_string(),
        policy_path: policy.as_ref().map(|(path, _)| path.clone()),
        policy: policy.map(|(_, text)| text),
    })
}

#[cfg(test)]
#[path = "../tests/unit/pr_policy_tests.rs"]
mod tests;
