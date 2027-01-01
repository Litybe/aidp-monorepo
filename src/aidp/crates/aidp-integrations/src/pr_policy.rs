//! Gathers what the approvals policy of a pull request reads: its files, authors, approvals and
//! base, and the policy file of the default branch (never the one the pull request brings).

use crate::gh::{gh_stdout, repo_slug};
use crate::graphql_args::GraphqlArgs;
use crate::graphql_reply::graphql_reply;
use crate::integration_error::gh_says_http_404;
use crate::models::constants::gh_args::{API_COMMAND, HEADER_FLAG, JQ_FLAG, PAGINATE_FLAG};
use crate::models::constants::pr_policy::{
    BOT_TYPENAME, FACTS_LABEL, FACTS_QUERY, FILES_JQ, FILES_LABEL, MAX_COMMITS, MAX_FILES,
    MISSING_PULL_REQUEST, NO_REPOSITORY, POLICY_LABEL, RAW_ACCEPT_HEADER, STATUS_ADDED,
    STATUS_COPIED, STATUS_REMOVED, TOO_MANY_COMMITS, TOO_MANY_FILES,
};
use crate::models::pr_policy_inputs::PrPolicyInputs;
use crate::models::wire_actor::WireActor;
use crate::models::wire_connection::WireConnection;
use crate::models::wire_envelope::WireEnvelope;
use crate::models::wire_listed_file::WireListedFile;
use crate::models::wire_pull_request::WirePullRequest;
use crate::models::wire_repository::WireRepository;
use crate::pr::ReviewState;
use crate::IntegrationError;
use aidp_flows::models::constants::ai_reviewer::LEGACY_POLICY_FILE_NAMES;
use aidp_flows::models::constants::policy::POLICY_FILE_NAMES;
use aidp_flows::models::enums::FileChange;
use aidp_flows::models::{ChangedFile, PolicyAccount, PullRequestFacts};
use serde::Deserialize;
use serde_json::Value;

/// The account of an `author` or `user` node; a deleted or unlinked account is nobody.
fn account(actor: Option<&WireActor>) -> Option<PolicyAccount> {
    let actor = actor?;
    let login = actor.login.as_deref().unwrap_or_default();
    (!login.is_empty())
        .then(|| PolicyAccount::new(login, actor.typename.as_deref() == Some(BOT_TYPENAME)))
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
        let entry: Value = serde_json::from_str(line).map_err(IntegrationError::upstream_from)?;
        let entry = WireListedFile::deserialize(entry).unwrap_or_default();
        let status = entry.status.as_deref().unwrap_or_default();
        let previous = entry.previous.as_deref().unwrap_or_default();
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
            path: entry.path.clone().unwrap_or_default(),
            change,
        });
    }
    if files.len() >= MAX_FILES {
        return Err(IntegrationError::conflict(TOO_MANY_FILES.to_string()));
    }
    Ok(files)
}

/// The facts of the `pullRequest` node of the facts query. An approval counts when it is on the
/// head commit and comes from an account that can push.
pub fn facts_of(
    pull_request: &WirePullRequest,
    files: Vec<ChangedFile>,
) -> Result<PullRequestFacts, IntegrationError> {
    let total = pull_request
        .commits
        .as_ref()
        .and_then(|commits| commits.total_count);
    if total.is_none_or(|count| count > MAX_COMMITS) {
        return Err(IntegrationError::conflict(TOO_MANY_COMMITS.to_string()));
    }
    let opened_by = account(pull_request.author.as_ref()).unwrap_or_default();
    let mut authors = Vec::new();
    push_distinct(
        &mut authors,
        Some(opened_by.clone()).filter(|opener| !opener.login.is_empty()),
    );
    for node in WireConnection::items(&pull_request.commits) {
        let Some(commit) = &node.commit else {
            continue;
        };
        for author in WireConnection::items(&commit.authors) {
            push_distinct(&mut authors, account(author.user.as_deref()));
        }
    }
    let head_sha = pull_request.head_ref_oid.as_deref().unwrap_or_default();
    let mut approved_by = Vec::new();
    for review in WireConnection::items(&pull_request.latest_opinionated_reviews) {
        let counts = review.state == Some(ReviewState::Approved)
            && review.author_can_push_to_repository == Some(true)
            && review
                .commit
                .as_ref()
                .and_then(|commit| commit.oid.as_deref())
                == Some(head_sha);
        if counts {
            push_distinct(&mut approved_by, account(review.author.as_ref()));
        }
    }
    Ok(PullRequestFacts {
        files,
        diff_lines: pull_request.additions.unwrap_or_default()
            + pull_request.deletions.unwrap_or_default(),
        authors,
        opened_by,
        approved_by,
        base: pull_request.base_ref_name.clone().unwrap_or_default(),
        classifiers: Default::default(),
    })
}

fn fetch_repository(
    owner: &str,
    name: &str,
    number: u64,
) -> Result<WireRepository, IntegrationError> {
    let args = GraphqlArgs::new(FACTS_QUERY)
        .string("owner", owner)
        .string("name", name)
        .typed("number", number)
        .into_vec();
    let body = gh_stdout(
        FACTS_LABEL,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .map_err(IntegrationError::upstream_from)?;
    let parsed = graphql_reply(&body).map_err(IntegrationError::upstream_from)?;
    WireEnvelope::deserialize(parsed)
        .unwrap_or_default()
        .data
        .and_then(|data| data.repository)
        .filter(|repository| repository.pull_request.is_some())
        .ok_or_else(|| IntegrationError::not_found(MISSING_PULL_REQUEST.to_string()))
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
            Err(error) if gh_says_http_404(&error.to_string()) => {}
            Err(error) => return Err(IntegrationError::upstream_from(error)),
        }
    }
    Ok(None)
}

/// Reads the policy file of `branch`: the neutral names first, then the legacy ones. A neutral
/// file found shadows the legacy location, which is then not read at all.
fn fetch_policy(slug: &str, branch: &str) -> Result<Option<(String, String)>, IntegrationError> {
    let found = match first_policy(slug, branch, &POLICY_FILE_NAMES)? {
        Some(neutral) => Some(neutral),
        None => first_policy(slug, branch, &LEGACY_POLICY_FILE_NAMES)?,
    };
    Ok(found.map(|(path, text)| (path.to_string(), text)))
}

/// Everything the approvals policy of pull request `pr` is evaluated from.
pub fn pr_policy_inputs(pr: u64, repo: Option<&str>) -> Result<PrPolicyInputs, IntegrationError> {
    let slug =
        repo_slug(repo)?.ok_or_else(|| IntegrationError::not_found(NO_REPOSITORY.to_string()))?;
    let (owner, name) = slug
        .split_once('/')
        .ok_or_else(|| IntegrationError::not_found(NO_REPOSITORY.to_string()))?;
    let repository = fetch_repository(owner, name, pr)?;
    let pull_request = repository.pull_request.unwrap_or_default();
    let endpoint = format!("repos/{slug}/pulls/{pr}/files");
    let listing = gh_stdout(
        FILES_LABEL,
        &[API_COMMAND, PAGINATE_FLAG, &endpoint, JQ_FLAG, FILES_JQ],
    )
    .map_err(IntegrationError::upstream_from)?;
    let facts = facts_of(&pull_request, changed_files(&listing)?)?;
    let default_branch = repository
        .default_branch_ref
        .and_then(|branch| branch.name)
        .unwrap_or_default();
    let policy = fetch_policy(&slug, &default_branch)?;
    Ok(PrPolicyInputs {
        facts,
        head_sha: pull_request.head_ref_oid.unwrap_or_default(),
        policy_path: policy.as_ref().map(|(path, _)| path.clone()),
        policy: policy.map(|(_, text)| text),
    })
}

#[cfg(test)]
#[path = "../tests/unit/pr_policy_tests.rs"]
mod tests;
