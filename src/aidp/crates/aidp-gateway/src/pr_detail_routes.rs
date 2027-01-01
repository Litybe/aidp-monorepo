//! Pull-request page routes: reads, comment and review writes, drafts and viewed marks.
//! Every write re-reads the PR state, writes through `pr_writes`, then refreshes caches and the bus.

use crate::models::constants::pr_detail_events::PR_COMMENT_CREATED;
use crate::models::file_blob::FileBlob;
use crate::models::line_target::LineTarget;
use crate::models::pr_comment_event::PrCommentEvent;
use crate::models::pr_comment_request::PrCommentRequest;
use crate::models::pr_detail_context::PrDetailContext;
use crate::models::pr_detail_query::PrDetailQuery;
use crate::models::pr_drafts_request::PrDraftsRequest;
use crate::models::pr_file_diff_response::PrFileDiffResponse;
use crate::models::pr_file_index::PrFileIndex;
use crate::models::pr_file_view::PrFileView;
use crate::models::pr_files_response::PrFilesResponse;
use crate::models::pr_review_comment_request::PrReviewCommentRequest;
use crate::models::pr_review_request::PrReviewRequest;
use crate::models::pr_review_submitted_event::PrReviewSubmittedEvent;
use crate::models::pr_viewed_request::PrViewedRequest;
use crate::models::pr_write_state::PrWriteState;
use crate::models::viewed_file_state::ViewedFileState;
use aidp_api_types::{DiffFile, StructuredDiff};
use aidp_gateway_base::models::constants::http_api::PATH_REQUIRED_MESSAGE;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_base::models::enums::pr_refusal_reason::PrRefusalReason;
use aidp_gateway_flows::prs::{handle_status, PrRouteError};
use aidp_gateway_sessions::diff_parser::{is_binary_patch, is_binary_path, parse_unified_diff};
use aidp_integrations::models::constants::review_post::{
    FILES_PER_PAGE, FIRST_PAGE, MAX_FILE_PAGES,
};
use aidp_integrations::models::enums::comment_kind::CommentKind;
use aidp_integrations::models::enums::review_event::ReviewEvent;
use aidp_integrations::models::pr_file::PrFile;
use aidp_integrations::models::review_draft::ReviewDraft;
use aidp_integrations::pr::wire_name;
use aidp_integrations::pr_detail::{line_in_diff, pr_detail, pr_file_diff, pr_files};
use aidp_integrations::pr_writes;
use aidp_unity::diff_alerts::unity_diff_alerts;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;

const MAX_FILE_DIFF_FALLBACKS: usize = 10;
const BAD_COMMENT_ID_MESSAGE: &str = "comment id must be numeric";

fn to_value(payload: impl Serialize) -> Result<Value, PrRouteError> {
    serde_json::to_value(payload).map_err(PrRouteError::from)
}

/// Parses a comment id from a route segment; anything but digits is a 400.
pub fn parse_comment_id(raw: &str) -> Result<u64, PrRouteError> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            BAD_COMMENT_ID_MESSAGE,
        ));
    }
    raw.parse()
        .map_err(|_| PrRouteError::refused(ApiStatus::BadRequest, BAD_COMMENT_ID_MESSAGE))
}

fn read_state(
    ctx: &PrDetailContext<'_>,
    repo: &str,
    number: u64,
) -> Result<PrWriteState, PrRouteError> {
    let status = handle_status(ctx.cache, repo, number, true)?;
    PrWriteState::from_status(&status).ok_or_else(|| {
        PrRouteError::refused(
            ApiStatus::Upstream,
            "pull request status carries no head sha",
        )
    })
}

fn finish(
    ctx: &PrDetailContext<'_>,
    event_name: &str,
    repo: &str,
    number: u64,
    event: impl Serialize,
    response: impl Serialize,
) -> Result<Value, PrRouteError> {
    ctx.cache.invalidate(ctx.bus, repo, number);
    ctx.squad.invalidate(ctx.bus);
    ctx.bus.emit(event_name, to_value(event)?);
    to_value(response)
}

fn find_file<'i>(
    ctx: &PrDetailContext<'_>,
    repo: &str,
    number: u64,
    path: &str,
    index: &'i mut PrFileIndex,
) -> Result<&'i PrFile, PrRouteError> {
    while !index.files.contains_key(path)
        && !index.complete
        && FIRST_PAGE + index.pages_read <= MAX_FILE_PAGES
    {
        let page = FIRST_PAGE + index.pages_read;
        let listed =
            pr_files(ctx.runner, repo, number, page, FILES_PER_PAGE).map_err(PrRouteError::from)?;
        index.pages_read += 1;
        index.complete = !listed.has_more;
        for file in listed.files {
            index.files.entry(file.filename.clone()).or_insert(file);
        }
    }
    index.files.get(path).ok_or_else(|| {
        PrRouteError::refused(
            ApiStatus::BadRequest,
            "the file is not part of the pull request diff",
        )
    })
}

fn ensure_in_diff(
    ctx: &PrDetailContext<'_>,
    repo: &str,
    number: u64,
    target: &LineTarget<'_>,
    index: &mut PrFileIndex,
) -> Result<(), PrRouteError> {
    let LineTarget {
        path,
        line,
        side,
        start_line,
    } = *target;
    let patch = match find_file(ctx, repo, number, path, index)?.patch.clone() {
        Some(patch) => patch,
        None => pr_file_diff(ctx.runner, repo, number, path).map_err(PrRouteError::from)?,
    };
    if line_in_diff(&patch, u64::from(line), side, start_line.map(u64::from)) {
        Ok(())
    } else {
        Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            "the line is outside the diff of the file",
        ))
    }
}

fn ensure_draft_in_diff(
    ctx: &PrDetailContext<'_>,
    repo: &str,
    number: u64,
    draft: &ReviewDraft,
    index: &mut PrFileIndex,
) -> Result<(), PrRouteError> {
    let target = LineTarget {
        path: &draft.path,
        line: draft.line,
        side: draft.side,
        start_line: draft.start_line,
    };
    ensure_in_diff(ctx, repo, number, &target, index)
}

fn ensure_own_comment(
    ctx: &PrDetailContext<'_>,
    state: &PrWriteState,
    repo: &str,
    kind: CommentKind,
    id: u64,
) -> Result<(), PrRouteError> {
    let author =
        pr_writes::comment_author(ctx.runner, repo, kind, id).map_err(PrRouteError::from)?;
    match &state.viewer {
        Some(viewer) if viewer.eq_ignore_ascii_case(&author) => Ok(()),
        _ => Err(PrRouteError::refused(
            ApiStatus::Forbidden,
            "only the author of a comment can change it",
        )),
    }
}

fn ensure_body(body: &str) -> Result<(), PrRouteError> {
    if body.trim().is_empty() {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            "the comment body is empty",
        ));
    }
    Ok(())
}

/// Reads the whole PR page: description, commits, reviews, comments, threads, reviewers.
pub fn handle_detail(
    ctx: &PrDetailContext<'_>,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    let detail = pr_detail(ctx.runner, &query.repo, query.number, ctx.bot_authors)
        .map_err(PrRouteError::from)?;
    to_value(detail)
}

/// The paths of `files` marked viewed at their current blob, and those changed since the last review.
fn files_with_viewed_state(
    ctx: &PrDetailContext<'_>,
    repo: &str,
    number: u64,
    files: &[PrFile],
) -> (HashSet<String>, Vec<String>) {
    let now: Vec<FileBlob> = files
        .iter()
        .filter_map(|file| {
            file.sha.as_ref().map(|sha| FileBlob {
                path: file.filename.clone(),
                sha: sha.clone(),
            })
        })
        .collect();
    let (states, since_last_review) = ctx.viewed.state_and_changes(repo, number, &now);
    let viewed = states
        .into_iter()
        .filter(|state| state.viewed)
        .map(|state| state.path)
        .collect();
    (viewed, since_last_review)
}

/// Reads one page of the PR's files.
pub fn handle_files(
    ctx: &PrDetailContext<'_>,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    let page = query.page.unwrap_or(FIRST_PAGE);
    let listed = pr_files(ctx.runner, &query.repo, query.number, page, FILES_PER_PAGE)
        .map_err(PrRouteError::from)?;
    let (viewed_paths, since_last_review) =
        files_with_viewed_state(ctx, &query.repo, query.number, &listed.files);
    let files = listed
        .files
        .into_iter()
        .map(|file| {
            let viewed = viewed_paths.contains(&file.filename);
            PrFileView { file, viewed }
        })
        .collect();
    to_value(PrFilesResponse {
        page: listed.page,
        per_page: listed.per_page,
        has_more: listed.has_more,
        files,
        since_last_review,
    })
}

/// Reads the full diff of one file, however large.
pub fn handle_file_diff(
    ctx: &PrDetailContext<'_>,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    let path = query
        .path
        .as_deref()
        .ok_or_else(|| PrRouteError::refused(ApiStatus::BadRequest, PATH_REQUIRED_MESSAGE))?;
    let diff =
        pr_file_diff(ctx.runner, &query.repo, query.number, path).map_err(PrRouteError::from)?;
    to_value(PrFileDiffResponse {
        path: path.to_string(),
        diff,
    })
}

/// Reads the structured diff (files, hunks, lines) of one PR.
pub fn handle_diff(
    ctx: &PrDetailContext<'_>,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    let status = handle_status(ctx.cache, &query.repo, query.number, false).ok();
    let page = query.page.unwrap_or(FIRST_PAGE);
    let listed = pr_files(ctx.runner, &query.repo, query.number, page, FILES_PER_PAGE)
        .map_err(PrRouteError::from)?;
    let (viewed_paths, _) = files_with_viewed_state(ctx, &query.repo, query.number, &listed.files);
    let mut total_insertions = 0u32;
    let mut total_deletions = 0u32;
    let mut fallbacks = 0usize;
    let files: Vec<DiffFile> = listed
        .files
        .into_iter()
        .map(|file| {
            let additions = u32::try_from(file.additions).unwrap_or(u32::MAX);
            let deletions = u32::try_from(file.deletions).unwrap_or(u32::MAX);
            total_insertions = total_insertions.saturating_add(additions);
            total_deletions = total_deletions.saturating_add(deletions);
            let path_binary = is_binary_path(&file.filename);
            let viewed = viewed_paths.contains(&file.filename);
            let patch = if path_binary || file.too_large {
                None
            } else if file.patch.is_some() {
                file.patch
            } else if file.additions + file.deletions > 0 && fallbacks < MAX_FILE_DIFF_FALLBACKS {
                fallbacks += 1;
                pr_file_diff(ctx.runner, &query.repo, query.number, &file.filename).ok()
            } else {
                None
            };
            let binary = path_binary || patch.as_deref().is_some_and(is_binary_patch);
            let hunks = if binary {
                Vec::new()
            } else {
                patch.as_deref().map(parse_unified_diff).unwrap_or_default()
            };
            DiffFile {
                path: file.filename,
                previous_path: file.previous_filename,
                status: file.status,
                additions,
                deletions,
                viewed,
                binary,
                too_large: file.too_large,
                hunks,
            }
        })
        .collect();
    let alerts = unity_diff_alerts(&files, !listed.has_more);
    to_value(StructuredDiff {
        title: status.as_ref().and_then(|found| found.title.clone()),
        branch: status.as_ref().map(|found| found.head.name.clone()),
        base_branch: status.as_ref().map(|found| found.base.name.clone()),
        repo: Some(query.repo.clone()),
        number: u32::try_from(query.number).ok(),
        head_sha: status.as_ref().and_then(|found| found.head.sha.clone()),
        state: status.as_ref().map(|found| wire_name(found.state)),
        commit_sha: None,
        commit_message: None,
        insertions: total_insertions,
        deletions: total_deletions,
        has_more: listed.has_more,
        files,
        alerts,
    })
}

/// Posts a conversation comment.
pub fn handle_comment_create(
    ctx: &PrDetailContext<'_>,
    request: PrCommentRequest,
) -> Result<Value, PrRouteError> {
    ensure_body(&request.body)?;
    let outcome =
        pr_writes::comment_create(ctx.runner, &request.repo, request.number, &request.body)
            .map_err(PrRouteError::from)?;
    let event = PrCommentEvent {
        repo: request.repo.clone(),
        number: request.number,
        comment_id: outcome.id,
        kind: CommentKind::Conversation,
    };
    finish(
        ctx,
        PR_COMMENT_CREATED,
        &request.repo,
        request.number,
        event,
        outcome,
    )
}

/// Edits a comment of the viewer; someone else's comment is a 403 with no write.
pub fn handle_comment_edit(
    ctx: &PrDetailContext<'_>,
    kind: CommentKind,
    id: u64,
    request: PrCommentRequest,
) -> Result<Value, PrRouteError> {
    ensure_body(&request.body)?;
    let state = read_state(ctx, &request.repo, request.number)?;
    comment_edit_with_state(ctx, &state, kind, id, request)
}

fn comment_edit_with_state(
    ctx: &PrDetailContext<'_>,
    state: &PrWriteState,
    kind: CommentKind,
    id: u64,
    request: PrCommentRequest,
) -> Result<Value, PrRouteError> {
    ensure_own_comment(ctx, state, &request.repo, kind, id)?;
    let outcome = pr_writes::comment_edit(ctx.runner, &request.repo, kind, id, &request.body)
        .map_err(PrRouteError::from)?;
    let event = PrCommentEvent {
        repo: request.repo.clone(),
        number: request.number,
        comment_id: id,
        kind,
    };
    finish(
        ctx,
        "pr.comment_updated",
        &request.repo,
        request.number,
        event,
        outcome,
    )
}

/// Deletes a comment of the viewer; someone else's comment is a 403 with no write.
pub fn handle_comment_delete(
    ctx: &PrDetailContext<'_>,
    kind: CommentKind,
    id: u64,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    let state = read_state(ctx, &query.repo, query.number)?;
    comment_delete_with_state(ctx, &state, kind, id, query)
}

fn comment_delete_with_state(
    ctx: &PrDetailContext<'_>,
    state: &PrWriteState,
    kind: CommentKind,
    id: u64,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    ensure_own_comment(ctx, state, &query.repo, kind, id)?;
    pr_writes::comment_delete(ctx.runner, &query.repo, kind, id).map_err(PrRouteError::from)?;
    let event = PrCommentEvent {
        repo: query.repo.clone(),
        number: query.number,
        comment_id: id,
        kind,
    };
    finish(
        ctx,
        "pr.comment_deleted",
        &query.repo,
        query.number,
        &event,
        &event,
    )
}

/// Posts an inline comment on a changed line; a line outside the diff is a 400 with no write.
pub fn handle_review_comment_create(
    ctx: &PrDetailContext<'_>,
    request: PrReviewCommentRequest,
) -> Result<Value, PrRouteError> {
    ensure_body(&request.body)?;
    let state = read_state(ctx, &request.repo, request.number)?;
    review_comment_create_with_state(ctx, &state, request)
}

fn review_comment_create_with_state(
    ctx: &PrDetailContext<'_>,
    state: &PrWriteState,
    request: PrReviewCommentRequest,
) -> Result<Value, PrRouteError> {
    let target = LineTarget {
        path: &request.path,
        line: request.line,
        side: request.side,
        start_line: request.start_line,
    };
    ensure_in_diff(
        ctx,
        &request.repo,
        request.number,
        &target,
        &mut PrFileIndex::default(),
    )?;
    let draft = ReviewDraft {
        id: format!("{}:{}", request.path, request.line),
        path: request.path.clone(),
        line: request.line,
        side: request.side,
        start_line: request.start_line,
        start_side: request.start_side,
        body: request.body.clone(),
    };
    let outcome = pr_writes::inline_comment_create(
        ctx.runner,
        &request.repo,
        request.number,
        &state.head_sha,
        &draft,
    )
    .map_err(PrRouteError::from)?;
    let event = PrCommentEvent {
        repo: request.repo.clone(),
        number: request.number,
        comment_id: outcome.id,
        kind: CommentKind::Review,
    };
    finish(
        ctx,
        PR_COMMENT_CREATED,
        &request.repo,
        request.number,
        event,
        outcome,
    )
}

/// Reads the local drafts of a PR.
pub fn handle_drafts_get(
    ctx: &PrDetailContext<'_>,
    query: &PrDetailQuery,
) -> Result<Value, PrRouteError> {
    to_value(ctx.drafts.get(&query.repo, query.number))
}

/// Replaces the local drafts of a PR.
pub fn handle_drafts_put(
    ctx: &PrDetailContext<'_>,
    request: PrDraftsRequest,
) -> Result<Value, PrRouteError> {
    ctx.drafts
        .put(&request.repo, request.number, request.drafts.clone())
        .map_err(PrRouteError::store)?;
    to_value(request.drafts)
}

fn ensure_review_allowed(
    state: &PrWriteState,
    request: &PrReviewRequest,
    draft_count: usize,
) -> Result<(), PrRouteError> {
    let judges = matches!(
        request.event,
        ReviewEvent::Approve | ReviewEvent::RequestChanges
    );
    if judges && state.is_own_pr() {
        return Err(PrRouteError::refused(
            ApiStatus::Conflict,
            "cannot approve or request changes on your own pull request",
        )
        .because(PrRefusalReason::OwnPr));
    }
    if request.event == ReviewEvent::Comment && request.body.trim().is_empty() && draft_count == 0 {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            "a comment review needs a summary or at least one draft",
        ));
    }
    Ok(())
}

/// Submits the stored drafts as one review; the drafts are cleared only when GitHub accepted it.
pub fn handle_review_submit(
    ctx: &PrDetailContext<'_>,
    request: PrReviewRequest,
) -> Result<Value, PrRouteError> {
    let state = read_state(ctx, &request.repo, request.number)?;
    review_submit_with_state(ctx, &state, request)
}

fn review_submit_with_state(
    ctx: &PrDetailContext<'_>,
    state: &PrWriteState,
    request: PrReviewRequest,
) -> Result<Value, PrRouteError> {
    let drafts = ctx.drafts.get(&request.repo, request.number);
    ensure_review_allowed(state, &request, drafts.len())?;
    let mut index = PrFileIndex::default();
    for draft in &drafts {
        ensure_draft_in_diff(ctx, &request.repo, request.number, draft, &mut index)?;
    }
    let outcome = pr_writes::review_submit(
        ctx.runner,
        &request.repo,
        request.number,
        &state.head_sha,
        request.event,
        &request.body,
        &drafts,
    )
    .map_err(PrRouteError::from)?;
    if let Err(error) = ctx.drafts.clear(&request.repo, request.number) {
        tracing::warn!(error = %error, "review submitted but its drafts could not be cleared");
    }
    let event = PrReviewSubmittedEvent {
        repo: request.repo.clone(),
        number: request.number,
        review_id: outcome.id,
        event: request.event,
        comment_count: outcome.comment_count,
    };
    finish(
        ctx,
        "pr.review_submitted",
        &request.repo,
        request.number,
        event,
        outcome,
    )
}

/// Marks or unmarks a file as viewed, keyed on its current blob sha.
pub fn handle_viewed(
    ctx: &PrDetailContext<'_>,
    request: PrViewedRequest,
) -> Result<Value, PrRouteError> {
    if request.viewed {
        let mut index = PrFileIndex::default();
        let file = find_file(
            ctx,
            &request.repo,
            request.number,
            &request.path,
            &mut index,
        )?;
        let sha = file.sha.clone().ok_or_else(|| {
            PrRouteError::refused(ApiStatus::BadRequest, "the file has no blob sha to mark")
        })?;
        ctx.viewed
            .mark(&request.repo, request.number, &request.path, &sha)
            .map_err(PrRouteError::store)?;
    } else {
        ctx.viewed
            .unmark(&request.repo, request.number, &request.path)
            .map_err(PrRouteError::store)?;
    }
    to_value(ViewedFileState {
        path: request.path,
        viewed: request.viewed,
    })
}

#[cfg(test)]
#[path = "../tests/unit/pr_detail_routes_tests.rs"]
mod pr_detail_routes_tests;
