//! Reading the open pull requests of the squad repositories through `gh`.

use crate::gh_runner::GhRunner;
use crate::graphql_args::GraphqlArgs;
use crate::graphql_reply::{graphql_reply, GraphqlReplyError};
use crate::models::constants::gh_args::{API_COMMAND, JQ_FLAG};
use crate::models::constants::squad::{
    ALIAS_PREFIX, DETAIL_BATCH_SIZE, GH_USER_LOGIN_JQ, GH_USER_PATH, LIST_BATCH_SIZE, LIST_FIELDS,
    MESSAGE_CALL_PANICKED, MESSAGE_INVALID_REPO, MESSAGE_KEPT_PREVIOUS, MESSAGE_LIST_TRUNCATED,
    MESSAGE_NO_DATA, MESSAGE_NO_LOGIN, MESSAGE_REPO_MISSING, PARALLEL_CALLS, PRS_PER_REPO,
    PR_FIELDS, THREAD_STATES_QUERY, TRANSIENT_HTTP_STATUSES, VARIABLE_ME, VARIABLE_NAME_PREFIX,
    VARIABLE_NUMBER_PREFIX, VARIABLE_OWNER_PREFIX,
};
use crate::models::enums::squad_degraded_kind::SquadDegradedKind;
use crate::models::squad_comment::SquadComment;
use crate::models::squad_degraded::SquadDegraded;
use crate::models::squad_listed_pr::SquadListedPr;
use crate::models::squad_pr::SquadPr;
use crate::models::squad_prs::SquadPrs;
use crate::models::squad_review::SquadReview;
use crate::models::wire_actor::WireActor;
use crate::models::wire_comment::WireComment;
use crate::models::wire_connection::WireConnection;
use crate::models::wire_pull_request::WirePullRequest;
use crate::models::wire_repository::WireRepository;
use crate::models::wire_review::WireReview;
use crate::models::wire_rollup::WireRollup;
use crate::models::wire_thread::WireThread;
use crate::pr::{Mergeable, ReviewDecision, ReviewState, StatusContextState};
use crate::pr_comments::SUMMARY_MARKER;
use crate::IntegrationError;
use aidp_core::clock::Clock;
use aidp_util::repo_slug::RepoSlug;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Login of the authenticated GitHub user.
pub fn me_login(runner: &dyn GhRunner) -> Result<String, IntegrationError> {
    let args = [API_COMMAND, GH_USER_PATH, JQ_FLAG, GH_USER_LOGIN_JQ].map(str::to_string);
    let login = runner.run(&args)?.trim().to_string();
    if login.is_empty() {
        Err(IntegrationError::upstream(MESSAGE_NO_LOGIN))
    } else {
        Ok(login)
    }
}

/// Splits `owner/name`, accepting only characters a GitHub slug can hold.
fn split_repo(slug: &str) -> Option<(&str, &str)> {
    RepoSlug::parse(slug).and_then(|_| slug.split_once('/'))
}

fn alias_of(index: usize) -> String {
    format!("{ALIAS_PREFIX}{index}")
}

fn repo_variables(index: usize) -> String {
    format!("${VARIABLE_OWNER_PREFIX}{index}:String!,${VARIABLE_NAME_PREFIX}{index}:String!,")
}

fn repository(index: usize) -> String {
    format!(
        "{alias}: repository(owner:${VARIABLE_OWNER_PREFIX}{index},name:${VARIABLE_NAME_PREFIX}{index})",
        alias = alias_of(index)
    )
}

/// Listing document: the open pull requests of `count` aliased repositories, scalars only.
fn list_query(count: usize) -> String {
    let variables: String = (0..count).map(repo_variables).collect();
    let selections: String = (0..count)
        .map(|i| {
            format!(
                "{repo}{{ pullRequests(states:OPEN,first:{PRS_PER_REPO},orderBy:{{field:UPDATED_AT,direction:DESC}}){{ pageInfo{{ hasNextPage }} nodes{{ {LIST_FIELDS} }} }} }} ",
                repo = repository(i)
            )
        })
        .collect();
    format!("query({variables}){{ {selections} }}")
}

/// Detail document: `count` aliased pull requests read in full.
fn detail_query(count: usize) -> String {
    let variables: String = (0..count)
        .map(|i| format!("{}${VARIABLE_NUMBER_PREFIX}{i}:Int!,", repo_variables(i)))
        .collect();
    let selections: String = (0..count)
        .map(|i| {
            format!(
                "{repo}{{ pullRequest(number:${VARIABLE_NUMBER_PREFIX}{i}){{ {PR_FIELDS} }} }} ",
                repo = repository(i)
            )
        })
        .collect();
    format!("query(${VARIABLE_ME}:String!,{variables}){{ {selections} }}")
}

fn repo_fields(args: GraphqlArgs, index: usize, owner: &str, name: &str) -> GraphqlArgs {
    args.string(&format!("{VARIABLE_OWNER_PREFIX}{index}"), owner)
        .string(&format!("{VARIABLE_NAME_PREFIX}{index}"), name)
}

fn list_args(batch: &[(&str, &str)]) -> Vec<String> {
    let mut args = GraphqlArgs::new(&list_query(batch.len()));
    for (index, (owner, name)) in batch.iter().enumerate() {
        args = repo_fields(args, index, owner, name);
    }
    args.into_vec()
}

/// Detail arguments; the numbers go through `-F` so GraphQL receives them as `Int`.
fn detail_args(targets: &[(&str, &str, u64)], me: &str) -> Vec<String> {
    let mut args = GraphqlArgs::new(&detail_query(targets.len())).string(VARIABLE_ME, me);
    for (index, (owner, name, number)) in targets.iter().enumerate() {
        args = repo_fields(args, index, owner, name)
            .typed(&format!("{VARIABLE_NUMBER_PREFIX}{index}"), number);
    }
    args.into_vec()
}

fn is_transient(message: &str) -> bool {
    TRANSIENT_HTTP_STATUSES
        .iter()
        .any(|status| message.contains(status))
}

fn squad_reply(text: &str) -> Result<Value, IntegrationError> {
    graphql_reply(text).map_err(|error| match error {
        GraphqlReplyError::Json(_) => IntegrationError::upstream(MESSAGE_NO_DATA),
        refused => IntegrationError::upstream_from(refused),
    })
}

/// The `data` object of a GraphQL call.
fn graphql_data(runner: &dyn GhRunner, args: &[String]) -> Result<Value, IntegrationError> {
    let text = runner.run(args)?;
    squad_reply(&text)?
        .get("data")
        .filter(|data| data.is_object())
        .cloned()
        .ok_or_else(|| IntegrationError::upstream(MESSAGE_NO_DATA))
}

/// The `data` of every call, [`PARALLEL_CALLS`] at a time, in call order.
fn run_all(runner: &dyn GhRunner, calls: &[Vec<String>]) -> Vec<Result<Value, IntegrationError>> {
    let mut results = Vec::with_capacity(calls.len());
    for wave in calls.chunks(PARALLEL_CALLS) {
        std::thread::scope(|scope| {
            let handles: Vec<_> = wave
                .iter()
                .map(|args| scope.spawn(move || graphql_data(runner, args)))
                .collect();
            results.extend(handles.into_iter().map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err(IntegrationError::upstream(MESSAGE_CALL_PANICKED)))
            }));
        });
    }
    results
}

/// Reads every batch. GitHub times out on a query it finds too heavy, so a batch it
/// answers 502, 503 or 504 is split in halves, and a single item is retried once.
fn read_batches<'a, T>(
    batches: Vec<&'a [T]>,
    runner: &dyn GhRunner,
    args_of: impl Fn(&[T]) -> Vec<String>,
) -> Vec<(&'a [T], Result<Value, IntegrationError>)> {
    let mut read = Vec::new();
    let mut pending: Vec<(&'a [T], bool)> =
        batches.into_iter().map(|batch| (batch, false)).collect();
    while !pending.is_empty() {
        let calls: Vec<Vec<String>> = pending.iter().map(|(batch, _)| args_of(batch)).collect();
        let mut next = Vec::new();
        for ((batch, retried), answer) in pending.into_iter().zip(run_all(runner, &calls)) {
            match answer {
                Err(error) if is_transient(&error.to_string()) && batch.len() > 1 => {
                    let (left, right) = batch.split_at(batch.len() / 2);
                    next.push((left, false));
                    next.push((right, false));
                }
                Err(error) if is_transient(&error.to_string()) && !retried => {
                    next.push((batch, true))
                }
                answer => read.push((batch, answer)),
            }
        }
        pending = next;
    }
    read
}

fn pairs_of<'a>(slugs: &[&'a str]) -> Vec<(&'a str, &'a str)> {
    slugs.iter().filter_map(|slug| split_repo(slug)).collect()
}

fn triples_of<'a>(targets: &[&'a SquadListedPr]) -> Vec<(&'a str, &'a str, u64)> {
    targets
        .iter()
        .filter_map(|target| {
            split_repo(&target.repo).map(|(owner, name)| (owner, name, target.number))
        })
        .collect()
}

/// Enum read from a GitHub upper-case value, for enums serialized in snake case.
fn lowercase_enum<T: DeserializeOwned>(text: Option<&str>) -> Option<T> {
    serde_json::from_value(Value::String(text?.to_lowercase())).ok()
}

fn login_of(actor: &Option<WireActor>) -> String {
    actor
        .as_ref()
        .and_then(|actor| actor.login.clone())
        .unwrap_or_default()
}

fn pull_request_of(node: &Value) -> WirePullRequest {
    WirePullRequest::deserialize(node).unwrap_or_default()
}

fn parse_review(node: &WireReview) -> SquadReview {
    SquadReview {
        author: login_of(&node.author),
        state: node.state.unwrap_or(ReviewState::Unknown),
        commit_oid: node.commit.as_ref().and_then(|commit| commit.oid.clone()),
        submitted_at: node.submitted_at.clone(),
    }
}

fn parse_comment(node: &WireComment) -> SquadComment {
    SquadComment {
        id: node.id.clone().unwrap_or_default(),
        author: login_of(&node.author),
        created_at: node.created_at.clone().unwrap_or_default(),
        body_marker: node
            .body
            .as_deref()
            .is_some_and(|body| body.contains(SUMMARY_MARKER)),
    }
}

/// Issue comments and review-thread comments of a pull request, oldest first.
fn parse_recent_comments(node: &WirePullRequest) -> Vec<SquadComment> {
    let thread_comments = WireConnection::items(&node.recent_threads)
        .iter()
        .flat_map(|thread| WireConnection::items(&thread.comments));
    let mut comments: Vec<SquadComment> = WireConnection::items(&node.recent_comments)
        .iter()
        .chain(thread_comments)
        .map(parse_comment)
        .collect();
    comments.sort_by(|left, right| left.created_at.cmp(&right.created_at));
    comments
}

fn rollup_state(node: &WirePullRequest) -> Option<StatusContextState> {
    let commit = WireConnection::items(&node.commits)
        .first()?
        .commit
        .as_ref()?;
    WireRollup::deserialize(&commit.status_check_rollup)
        .ok()?
        .state
}

fn review_decision(node: &WirePullRequest) -> Option<ReviewDecision> {
    lowercase_enum(node.review_decision.as_deref())
}

fn mergeable(node: &WirePullRequest) -> Mergeable {
    lowercase_enum(node.mergeable.as_deref()).unwrap_or(Mergeable::Unknown)
}

fn parse_listed(repo: &str, node: &WirePullRequest) -> SquadListedPr {
    SquadListedPr {
        repo: repo.to_string(),
        number: node.number.unwrap_or(0),
        updated_at: node.updated_at.clone().unwrap_or_default(),
        head_sha: node.head_ref_oid.clone().unwrap_or_default(),
        is_draft: node.is_draft.unwrap_or(false),
        mergeable: mergeable(node),
        review_decision: review_decision(node),
        checks_state: rollup_state(node),
    }
}

/// The cached pull request with the states the listing reads afresh.
fn refreshed(cached: &SquadPr, listed: &SquadListedPr) -> SquadPr {
    SquadPr {
        is_draft: listed.is_draft,
        mergeable: listed.mergeable,
        review_decision: listed.review_decision,
        checks_state: listed.checks_state,
        ..cached.clone()
    }
}

fn unresolved_in(node: &WirePullRequest) -> u64 {
    WireConnection::items(&node.review_threads)
        .iter()
        .filter(|thread| {
            let thread = WireThread::deserialize(*thread).unwrap_or_default();
            !thread.is_resolved.unwrap_or(false)
        })
        .count() as u64
}

/// Unresolved threads of one pull request, over every page of them.
fn all_unresolved(runner: &dyn GhRunner, slug: &str, number: u64) -> Result<u64, IntegrationError> {
    let (owner, name) =
        split_repo(slug).ok_or_else(|| IntegrationError::upstream(MESSAGE_INVALID_REPO))?;
    let args = GraphqlArgs::new(THREAD_STATES_QUERY)
        .paginated()
        .string("owner", owner)
        .string("name", name)
        .typed("number", number)
        .into_vec();
    let pages: Vec<Value> = serde_json::from_value(squad_reply(&runner.run(&args)?)?)
        .map_err(|_| IntegrationError::upstream(MESSAGE_NO_DATA))?;
    pages.iter().try_fold(0, |total, page| {
        let pull = page
            .pointer("/data/repository/pullRequest")
            .ok_or_else(|| IntegrationError::upstream(MESSAGE_NO_DATA))?;
        Ok(total + unresolved_in(&pull_request_of(pull)))
    })
}

fn parse_pr(repo: &str, node: &WirePullRequest) -> SquadPr {
    SquadPr {
        repo: repo.to_string(),
        number: node.number.unwrap_or(0),
        title: node.title.clone().unwrap_or_default(),
        url: node.url.clone().unwrap_or_default(),
        is_draft: node.is_draft.unwrap_or(false),
        author: login_of(&node.author),
        created_at: node.created_at.clone().unwrap_or_default(),
        updated_at: node.updated_at.clone().unwrap_or_default(),
        base_ref: node.base_ref_name.clone().unwrap_or_default(),
        head_ref: node.head_ref_name.clone().unwrap_or_default(),
        head_sha: node.head_ref_oid.clone().unwrap_or_default(),
        mergeable: mergeable(node),
        review_decision: review_decision(node),
        review_requests: WireConnection::items(&node.review_requests)
            .iter()
            .filter_map(|request| {
                let reviewer = request.requested_reviewer.as_ref()?;
                reviewer.login.clone().or_else(|| reviewer.slug.clone())
            })
            .collect(),
        my_reviews: WireConnection::items(&node.reviews)
            .iter()
            .map(parse_review)
            .collect(),
        commits: node
            .commits
            .as_ref()
            .and_then(|commits| commits.total_count)
            .unwrap_or(0),
        checks_state: rollup_state(node),
        unresolved_threads: unresolved_in(node),
        comments: node
            .comments
            .as_ref()
            .and_then(|comments| comments.total_count)
            .unwrap_or(0),
        labels: WireConnection::items(&node.labels)
            .iter()
            .filter_map(|label| label.name.clone())
            .collect(),
        recent_comments: parse_recent_comments(node),
    }
}

/// What one fetch gathers: the pull requests to serve and what could not be read.
struct Gathered<'a> {
    previous: Option<&'a SquadPrs>,
    prs: Vec<SquadPr>,
    degraded: Vec<SquadDegraded>,
}

impl Gathered<'_> {
    /// Reports a failed read and serves the cached pull requests it covered, if any.
    fn keep_previous(
        &mut self,
        kind: SquadDegradedKind,
        repos: Vec<String>,
        message: String,
        covered: impl Fn(&SquadPr) -> bool,
    ) {
        let kept: Vec<SquadPr> = self
            .previous
            .map(|previous| {
                previous
                    .prs
                    .iter()
                    .filter(|pr| covered(pr))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let message = if kept.is_empty() {
            message
        } else {
            format!("{message} ({MESSAGE_KEPT_PREVIOUS})")
        };
        self.prs.extend(kept);
        self.degraded.push(SquadDegraded {
            kind,
            repos,
            message,
        });
    }

    /// Takes the listing of one batch of repositories; a failure keeps their cached pull requests.
    fn list_batch(
        &mut self,
        slugs: &[&str],
        read: Result<Value, IntegrationError>,
        listed: &mut Vec<SquadListedPr>,
    ) {
        let data = match read {
            Ok(data) => data,
            Err(error) => {
                let repos: Vec<String> = slugs.iter().map(|slug| slug.to_string()).collect();
                return self.keep_previous(
                    SquadDegradedKind::Batch,
                    repos,
                    error.to_string(),
                    |pr| slugs.contains(&pr.repo.as_str()),
                );
            }
        };
        for (index, slug) in slugs.iter().enumerate() {
            match data.get(alias_of(index)).filter(|repo| !repo.is_null()) {
                Some(repo) => {
                    let repo = WireRepository::deserialize(repo).unwrap_or_default();
                    listed.extend(
                        WireConnection::items(&repo.pull_requests)
                            .iter()
                            .map(|node| parse_listed(slug, node)),
                    );
                    let more = repo
                        .pull_requests
                        .as_ref()
                        .and_then(|prs| prs.page_info.as_ref())
                        .and_then(|page| page.has_next_page);
                    if more == Some(true) {
                        self.degraded.push(SquadDegraded {
                            kind: SquadDegradedKind::Repo,
                            repos: vec![slug.to_string()],
                            message: MESSAGE_LIST_TRUNCATED.to_string(),
                        });
                    }
                }
                None => self.keep_previous(
                    SquadDegradedKind::Repo,
                    vec![slug.to_string()],
                    MESSAGE_REPO_MISSING.to_string(),
                    |pr| pr.repo == *slug,
                ),
            }
        }
    }

    /// Takes the full read of one batch of pull requests; a failure keeps their cached version.
    fn detail_batch(
        &mut self,
        targets: &[&SquadListedPr],
        read: Result<Value, IntegrationError>,
        runner: &dyn GhRunner,
    ) {
        let data = match read {
            Ok(data) => data,
            Err(error) => {
                let mut repos: Vec<String> =
                    targets.iter().map(|target| target.repo.clone()).collect();
                repos.dedup();
                return self.keep_previous(
                    SquadDegradedKind::Batch,
                    repos,
                    error.to_string(),
                    |pr| {
                        targets
                            .iter()
                            .any(|target| target.repo == pr.repo && target.number == pr.number)
                    },
                );
            }
        };
        for (index, target) in targets.iter().enumerate() {
            let node = data
                .get(alias_of(index))
                .and_then(|repo| repo.get("pullRequest"))
                .filter(|node| !node.is_null());
            if let Some(node) = node {
                let node = pull_request_of(node);
                let mut pr = parse_pr(&target.repo, &node);
                let more = node
                    .review_threads
                    .as_ref()
                    .and_then(|threads| threads.page_info.as_ref())
                    .and_then(|page| page.has_next_page);
                if more == Some(true) {
                    match all_unresolved(runner, &target.repo, target.number) {
                        Ok(unresolved) => pr.unresolved_threads = unresolved,
                        Err(error) => self.degraded.push(SquadDegraded {
                            kind: SquadDegradedKind::Repo,
                            repos: vec![target.repo.clone()],
                            message: error.to_string(),
                        }),
                    }
                }
                self.prs.push(pr);
            }
        }
    }
}

/// Open pull requests of `repos`: a light listing of every repository, then a full read of
/// the pull requests that changed since `previous` only. A read that fails keeps the cached
/// pull requests it covered and is reported in `degraded`.
pub fn squad_prs(
    repos: &[String],
    me: &str,
    runner: &dyn GhRunner,
    clock: &dyn Clock,
    previous: Option<&SquadPrs>,
) -> SquadPrs {
    let mut gathered = Gathered {
        previous,
        prs: Vec::new(),
        degraded: Vec::new(),
    };
    let (valid, invalid): (Vec<&str>, Vec<&str>) = repos
        .iter()
        .map(String::as_str)
        .partition(|slug| split_repo(slug).is_some());
    gathered
        .degraded
        .extend(invalid.into_iter().map(|slug| SquadDegraded {
            kind: SquadDegradedKind::Repo,
            repos: vec![slug.to_string()],
            message: MESSAGE_INVALID_REPO.to_string(),
        }));
    let mut listed = Vec::new();
    let list_batches: Vec<&[&str]> = valid.chunks(LIST_BATCH_SIZE).collect();
    for (batch, read) in read_batches(list_batches, runner, |batch| list_args(&pairs_of(batch))) {
        gathered.list_batch(batch, read, &mut listed);
    }
    let cached: BTreeMap<(&str, u64), &SquadPr> = previous
        .map(|previous| {
            previous
                .prs
                .iter()
                .map(|pr| ((pr.repo.as_str(), pr.number), pr))
                .collect()
        })
        .unwrap_or_default();
    let mut changed: Vec<&SquadListedPr> = Vec::new();
    for item in &listed {
        match cached.get(&(item.repo.as_str(), item.number)) {
            Some(pr) if pr.updated_at == item.updated_at && pr.head_sha == item.head_sha => {
                gathered.prs.push(refreshed(pr, item));
            }
            _ => changed.push(item),
        }
    }
    let detail_batches: Vec<&[&SquadListedPr]> = changed.chunks(DETAIL_BATCH_SIZE).collect();
    for (batch, read) in read_batches(detail_batches, runner, |batch| {
        detail_args(&triples_of(batch), me)
    }) {
        gathered.detail_batch(batch, read, runner);
    }
    let Gathered {
        mut prs, degraded, ..
    } = gathered;
    prs.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    SquadPrs {
        fetched_at: clock.now_rfc3339(),
        me: me.to_string(),
        repos: valid.iter().map(|slug| slug.to_string()).collect(),
        prs,
        degraded,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fetch_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/squad_fetch_comments_tests.rs"]
mod squad_fetch_comments_tests;
