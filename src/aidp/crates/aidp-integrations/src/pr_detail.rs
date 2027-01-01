//! Read-only GitHub access for a PR page: detail, paginated files, file diff and hunk checks.

use crate::gh::{derive_review_thread, THREADS_QUERY};
use crate::graphql_args::GraphqlArgs;
use crate::graphql_reply::graphql_reply;
use crate::models::comment_point::CommentPoint;
use crate::models::constants::gh_args::{API_COMMAND, HEADER_FLAG};
use crate::models::constants::review_post::{
    DIFF_ADDED, DIFF_NO_NEWLINE, DIFF_REMOVED, FIRST_PAGE,
};
use crate::models::enums::comment_kind::CommentKind;
use crate::models::global_comment::GlobalComment;
use crate::models::pr_commit::PrCommit;
use crate::models::pr_detail::PrDetail;
use crate::models::pr_file::PrFile;
use crate::models::pr_files_page::PrFilesPage;
use crate::models::pr_review_summary::PrReviewSummary;
use crate::models::raw_comment::RawComment;
use crate::models::raw_user::RawUser;
use crate::models::review_thread::ReviewThread;
use crate::models::wire_actor::WireActor;
use crate::models::wire_comment::WireComment;
use crate::models::wire_connection::WireConnection;
use crate::models::wire_data::WireData;
use crate::models::wire_pr_file::WirePrFile;
use crate::models::wire_pull_request::WirePullRequest;
use crate::points::split_points;
use crate::pr::{merge_graphql_pages, pr_status, PrStatus, ReviewState};
use crate::pr_comments::{attach_ids, convert};
use crate::pr_writes::run_gh;
use crate::squad::bots::is_bot;
use crate::IntegrationError;
use aidp_core::hunk_header;
use aidp_core::models::enums::diff_side::DiffSide;
use aidp_core::process_runner::ProcessRunner;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

const DETAIL_QUERY: &str = r#"
query($owner:String!,$name:String!,$number:Int!,$cursor:String){
  viewer{ login }
  repository(owner:$owner,name:$name){
    pullRequest(number:$number){
      body
      commits(first:100){ nodes{ commit{ oid messageHeadline authoredDate author{ name user{ login } } } } }
      reviews(first:100){ nodes{ databaseId author{ login } state body submittedAt url commit{ oid } } }
      reviewRequests(first:50){ nodes{ requestedReviewer{ ... on User{ login } ... on Team{ name } } } }
      comments(first:100,after:$cursor){ pageInfo{ hasNextPage endCursor } nodes{ databaseId author{ login } body createdAt url } }
      reviewThreads(first:100){ pageInfo{ hasNextPage } nodes{
        id isResolved isOutdated path line startLine
        comments(first:50){ totalCount nodes{ id databaseId author{ login } body createdAt url diffHunk } }
      } }
    }
  }
}"#;

const DIFF_ACCEPT: &str = "Accept: application/vnd.github.v3.diff";
const DIFF_HEADER_PREFIX: &str = "diff --git ";
const MAX_PATCH_BYTES: usize = 1024 * 1024;
const MAX_COMMENT_PAGES: usize = 50;
const MAX_FILES_PER_PAGE: u32 = 100;
const BAD_SLUG: &str = "repository slug (expected owner/name)";
const NO_PR: &str = "pull request";
const FILE_NOT_IN_DIFF: &str = "file in the pull request diff";

fn login_of(actor: &Option<WireActor>) -> String {
    actor
        .as_ref()
        .and_then(|actor| actor.login.clone())
        .unwrap_or_default()
}

fn split_slug(repo: &str) -> Result<(&str, &str), IntegrationError> {
    repo.split_once('/')
        .ok_or_else(|| IntegrationError::not_found(BAD_SLUG.to_string()))
}

fn graphql_page(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
    cursor: Option<&str>,
) -> Result<WireData, IntegrationError> {
    let (owner, name) = split_slug(repo)?;
    let mut args = GraphqlArgs::new(DETAIL_QUERY)
        .string("owner", owner)
        .string("name", name)
        .typed("number", number);
    if let Some(after) = cursor {
        args = args.string("cursor", after);
    }
    let body = graphql_reply(&run_gh(runner, args.into_vec())?)
        .map_err(IntegrationError::upstream_from)?;
    match body.get("data") {
        Some(data) if !data.is_null() => Ok(WireData::deserialize(data).unwrap_or_default()),
        _ => Err(IntegrationError::upstream(NO_PR)),
    }
}

fn pull_request_of(data: WireData) -> Option<WirePullRequest> {
    data.repository?.pull_request
}

fn next_cursor(comments: Option<&WireConnection<WireComment>>) -> Option<String> {
    let info = comments?.page_info.as_ref()?;
    if !info.has_next_page? {
        return None;
    }
    info.end_cursor.clone()
}

/// Every review thread node, for a pull request holding more than one page of them.
fn all_thread_nodes(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
) -> Result<Vec<Value>, IntegrationError> {
    let (owner, name) = split_slug(repo)?;
    let args = GraphqlArgs::new(THREADS_QUERY)
        .paginated()
        .string("owner", owner)
        .string("name", name)
        .typed("number", number);
    let reply = run_gh(runner, args.into_vec())?;
    merge_graphql_pages(graphql_reply(&reply).map_err(IntegrationError::upstream_from)?)
        .and_then(|data| pull_request_of(WireData::deserialize(data).unwrap_or_default()))
        .and_then(|pr| pr.review_threads)
        .and_then(|threads| threads.nodes)
        .ok_or_else(|| IntegrationError::upstream(NO_PR))
}

/// Fetches the viewer and the pull request in one GraphQL query, looping its cursor until every
/// comment is read.
fn fetch_detail_data(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
) -> Result<(String, WirePullRequest), IntegrationError> {
    let data = graphql_page(runner, repo, number, None)?;
    let viewer = login_of(&data.viewer);
    let mut pr = pull_request_of(data)
        .ok_or_else(|| IntegrationError::not_found(format!("{NO_PR} #{number}")))?;
    let first = pr.comments.take();
    let mut cursor = next_cursor(first.as_ref());
    let mut comments = first.and_then(|page| page.nodes).unwrap_or_default();
    let mut pages = 1;
    while let Some(after) = cursor {
        if pages >= MAX_COMMENT_PAGES {
            tracing::warn!(
                repo,
                number,
                pages,
                "pull request comments truncated at the page cap"
            );
            break;
        }
        let page = pull_request_of(graphql_page(runner, repo, number, Some(&after))?)
            .and_then(|pr| pr.comments);
        cursor = next_cursor(page.as_ref());
        comments.extend(page.and_then(|page| page.nodes).unwrap_or_default());
        pages += 1;
    }
    pr.comments = Some(WireConnection {
        nodes: Some(comments),
        ..WireConnection::default()
    });
    let more_threads = pr
        .review_threads
        .as_ref()
        .and_then(|threads| threads.page_info.as_ref())
        .and_then(|page| page.has_next_page);
    if more_threads == Some(true) {
        pr.review_threads = Some(WireConnection {
            nodes: Some(all_thread_nodes(runner, repo, number)?),
            ..WireConnection::default()
        });
    }
    Ok((viewer, pr))
}

fn commits_of(pr: &WirePullRequest) -> Vec<PrCommit> {
    WireConnection::items(&pr.commits)
        .iter()
        .filter_map(|node| node.commit.as_ref())
        .map(|commit| {
            let author = commit.author.as_ref();
            PrCommit {
                sha: commit.oid.clone().unwrap_or_default(),
                message_headline: commit.message_headline.clone().unwrap_or_default(),
                author: author
                    .and_then(|actor| actor.user.as_ref())
                    .and_then(|user| user.login.clone())
                    .or_else(|| author.and_then(|actor| actor.name.clone())),
                authored_date: commit.authored_date.clone(),
            }
        })
        .collect()
}

fn review_points(id: Option<u64>, body: &str) -> Vec<CommentPoint> {
    if body.trim().is_empty() {
        return Vec::new();
    }
    let points = split_points(body);
    match id {
        Some(review_id) => attach_ids(review_id, points),
        None => points,
    }
}

fn reviews_of(pr: &WirePullRequest, bot_authors: &[String]) -> Vec<PrReviewSummary> {
    WireConnection::items(&pr.reviews)
        .iter()
        .map(|node| {
            let author = login_of(&node.author);
            let id = node.database_id;
            PrReviewSummary {
                id,
                bot: is_bot(&author, bot_authors),
                author,
                state: node.state.unwrap_or(ReviewState::Unknown),
                commit_sha: node.commit.as_ref().and_then(|commit| commit.oid.clone()),
                submitted_at: node.submitted_at.clone(),
                url: node.url.clone(),
                points: review_points(id, node.body.as_deref().unwrap_or_default()),
            }
        })
        .collect()
}

fn comments_of(nodes: &[WireComment], bot_authors: &[String]) -> Vec<GlobalComment> {
    let raw = nodes
        .iter()
        .map(|node| RawComment {
            id: node.database_id.unwrap_or_default(),
            user: Some(RawUser {
                login: login_of(&node.author),
            }),
            body: node.body.clone(),
            html_url: node.url.clone().unwrap_or_default(),
            created_at: node.created_at.clone().unwrap_or_default(),
        })
        .collect();
    convert(raw, CommentKind::Conversation, bot_authors)
}

fn requested_of(pr: &WirePullRequest) -> Vec<String> {
    WireConnection::items(&pr.review_requests)
        .iter()
        .filter_map(|node| node.requested_reviewer.as_ref())
        .filter_map(|reviewer| reviewer.login.clone().or_else(|| reviewer.name.clone()))
        .collect()
}

fn threads_of(pr: &WirePullRequest, viewer: &str) -> Result<Vec<ReviewThread>, IntegrationError> {
    let handed = HashSet::new();
    WireConnection::items(&pr.review_threads)
        .iter()
        .map(|node| {
            derive_review_thread(node, viewer, &handed).map_err(IntegrationError::upstream_from)
        })
        .collect()
}

/// Folds the paginated GraphQL data and an already-read status into the page document.
fn assemble(
    status: PrStatus,
    (viewer, pr): (String, WirePullRequest),
    bot_authors: &[String],
) -> Result<PrDetail, IntegrationError> {
    Ok(PrDetail {
        status,
        description: pr.body.clone().unwrap_or_default(),
        commits: commits_of(&pr),
        reviews: reviews_of(&pr, bot_authors),
        comments: comments_of(WireConnection::items(&pr.comments), bot_authors),
        threads: threads_of(&pr, &viewer)?,
        requested_reviewers: requested_of(&pr),
    })
}

/// Reads the PR page with an already-read status; one paginated GraphQL query.
pub fn pr_detail_with_status(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
    status: PrStatus,
    bot_authors: &[String],
) -> Result<PrDetail, IntegrationError> {
    assemble(
        status,
        fetch_detail_data(runner, repo, number)?,
        bot_authors,
    )
}

/// Reads the PR page: status, description, commits, reviews, comments, threads and reviewers.
pub fn pr_detail(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
    bot_authors: &[String],
) -> Result<PrDetail, IntegrationError> {
    let status = pr_status(Some(repo), Some(number), None)?;
    pr_detail_with_status(runner, repo, number, status, bot_authors)
}

fn file_of(raw: &Value) -> PrFile {
    let raw = WirePrFile::deserialize(raw).unwrap_or_default();
    let patch = raw.patch.filter(|patch| patch.len() <= MAX_PATCH_BYTES);
    PrFile {
        filename: raw.filename.unwrap_or_default(),
        status: raw.status.unwrap_or_default(),
        additions: raw.additions.unwrap_or_default(),
        deletions: raw.deletions.unwrap_or_default(),
        too_large: patch.is_none(),
        patch,
        previous_filename: raw.previous_filename,
        sha: raw.sha,
    }
}

/// Parses one REST page of PR files; a full page means another may follow.
pub fn parse_files_page(
    body: &str,
    page: u32,
    per_page: u32,
) -> Result<PrFilesPage, IntegrationError> {
    let raw: Vec<Value> = serde_json::from_str(body).map_err(IntegrationError::upstream_from)?;
    Ok(PrFilesPage {
        page,
        per_page,
        has_more: raw.len() >= per_page as usize,
        files: raw.iter().map(file_of).collect(),
    })
}

/// One page of the PR's files; a missing or over 1 MiB patch is dropped and flagged `too_large`.
pub fn pr_files(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
    page: u32,
    per_page: u32,
) -> Result<PrFilesPage, IntegrationError> {
    let page = page.max(FIRST_PAGE);
    let per_page = per_page.clamp(FIRST_PAGE, MAX_FILES_PER_PAGE);
    let path = format!("repos/{repo}/pulls/{number}/files?per_page={per_page}&page={page}");
    let body = run_gh(runner, vec![API_COMMAND.to_string(), path])?;
    parse_files_page(&body, page, per_page)
}

/// Cuts the section of `path` out of a full unified PR diff.
pub fn slice_file_diff(full_diff: &str, path: &str) -> Option<String> {
    let suffix = format!(" b/{path}");
    let mut section = String::new();
    let mut inside = false;
    for line in full_diff.split_inclusive('\n') {
        if line.starts_with(DIFF_HEADER_PREFIX) {
            if inside {
                break;
            }
            inside = line.trim_end().ends_with(&suffix);
        }
        if inside {
            section.push_str(line);
        }
    }
    (!section.is_empty()).then_some(section)
}

/// The full diff of one file of the PR, however large.
pub fn pr_file_diff(
    runner: &dyn ProcessRunner,
    repo: &str,
    number: u64,
    path: &str,
) -> Result<String, IntegrationError> {
    let args = vec![
        API_COMMAND.to_string(),
        HEADER_FLAG.to_string(),
        DIFF_ACCEPT.to_string(),
        format!("repos/{repo}/pulls/{number}"),
    ];
    slice_file_diff(&run_gh(runner, args)?, path)
        .ok_or_else(|| IntegrationError::not_found(FILE_NOT_IN_DIFF.to_string()))
}

fn hunk_starts(line: &str) -> Option<(u64, u64)> {
    let (left, right) = hunk_header::ranges(line)?;
    Some((
        hunk_header::range_start(left)?,
        hunk_header::range_start(right)?,
    ))
}

/// For each hunk, the line numbers that exist on `side`.
fn side_lines_per_hunk(patch: &str, side: DiffSide) -> Vec<Vec<u64>> {
    let mut hunks: Vec<Vec<u64>> = Vec::new();
    let (mut left, mut right) = (0, 0);
    for line in patch.lines() {
        if let Some((left_start, right_start)) = hunk_starts(line) {
            (left, right) = (left_start, right_start);
            hunks.push(Vec::new());
            continue;
        }
        let Some(current) = hunks.last_mut() else {
            continue;
        };
        match line.chars().next() {
            Some(DIFF_ADDED) => {
                if side == DiffSide::Right {
                    current.push(right);
                }
                right += 1;
            }
            Some(DIFF_REMOVED) => {
                if side == DiffSide::Left {
                    current.push(left);
                }
                left += 1;
            }
            Some(DIFF_NO_NEWLINE) => {}
            _ => {
                current.push(if side == DiffSide::Left { left } else { right });
                left += 1;
                right += 1;
            }
        }
    }
    hunks
}

/// True when `line` (and `start_line` of a range) lies in one hunk of `patch` on `side`.
pub fn line_in_diff(patch: &str, line: u64, side: DiffSide, start_line: Option<u64>) -> bool {
    let start = start_line.unwrap_or(line);
    start <= line
        && side_lines_per_hunk(patch, side)
            .iter()
            .any(|hunk| hunk.contains(&start) && hunk.contains(&line))
}

#[cfg(test)]
#[path = "../tests/unit/pr_detail_tests.rs"]
mod pr_detail_tests;
