//! Pull requests: lists, page, comments, review and merge.

use super::*;
use crate::models::attention_list_response::AttentionListResponse;
use crate::models::attention_read_request::AttentionReadRequest;
use crate::models::attention_read_response::AttentionReadResponse;
use crate::models::comment_state_request::CommentStateRequest;
use crate::models::pr_detail_query::PrDetailQuery;
use crate::models::pr_mark_request::PrMarkRequest;
use crate::models::squad_prs_query::SquadPrsQuery;
use crate::pr_detail_routes as prd;
use aidp_integrations::models::enums::comment_kind::CommentKind;

pub(super) const QUERY_UNREAD: &str = "unread";
pub(super) const ATTENTION_READ_EVENT: &str = "pr.attention_read";
pub(super) const ATTENTION_READ_MESSAGE: &str = "fingerprints or all=true is required";

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        q,
        body,
        ..
    } = request;
    let qs = |key: &str| text_param(q, key);
    Ok(match (method.clone(), segs) {
        (Method::Get, ["prs", "status"]) => {
            let (repo, number) = match PrDetailQuery::pr_ref(&qs) {
                Ok(named) => named,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            let refresh = flag_param(q, QUERY_REFRESH, false);
            pr_reply(crate::prs::handle_status(
                &app.pr_status,
                &repo,
                number,
                refresh,
            ))
        }
        (Method::Get, ["prs"]) => {
            let query = match SquadPrsQuery::from_lookup(qs) {
                Ok(query) => query,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            if app.squad_prs.is_stale() {
                spawn_inbox_refresh(app);
            }
            pr_reply(crate::squad_prs::handle_list(
                &app.squad_prs,
                &app.pr_marks,
                &query,
                app.flows.as_deref(),
            ))
        }
        (Method::Post, ["prs", "refresh"]) => pr_reply(crate::squad_prs::handle_refresh(
            &app.squad_prs,
            &app.pr_marks,
            &app.pr_attention,
            &app.bus,
            &app.pr_status,
            app.flows.as_deref(),
        )),
        (Method::Get, ["prs", "attention"]) => {
            let unread = flag_param(q, QUERY_UNREAD, false);
            let items = app.pr_attention.list(unread);
            Reply::Json(
                STATUS_OK,
                serde_json::to_value(AttentionListResponse { items })?,
            )
        }
        (Method::Post, ["prs", "attention", "read"]) => {
            let request: AttentionReadRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            let has_fingerprints = request.fingerprints.as_ref().is_some_and(|f| !f.is_empty());
            if request.all != Some(true) && !has_fingerprints {
                return Ok(err(STATUS_BAD_REQUEST, ATTENTION_READ_MESSAGE));
            }
            let response = AttentionReadResponse {
                count: app.pr_attention.mark_read(&request),
            };
            let payload = serde_json::to_value(response)?;
            app.bus.emit(ATTENTION_READ_EVENT, payload.clone());
            Reply::Json(STATUS_OK, payload)
        }
        (Method::Post, ["prs", "marks"]) => {
            let request: PrMarkRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            pr_reply(crate::squad_prs::handle_mark(
                &app.squad_prs,
                &app.pr_marks,
                &app.bus,
                request,
            ))
        }
        (Method::Get, ["prs", "comments", "state"]) => {
            let (repo, number) = match PrDetailQuery::pr_ref(&qs) {
                Ok(named) => named,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            match app.pr_comment_state.read(&repo, number) {
                Ok(state) => Reply::Json(STATUS_OK, serde_json::to_value(state)?),
                Err(error) => err(STATUS_BAD_REQUEST, error),
            }
        }
        (Method::Post, ["prs", "comments", "state"]) => {
            let request: CommentStateRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            match app.pr_comment_state.set_point(
                &request.repo,
                request.number,
                &request.point_id,
                request.state,
            ) {
                Ok(state) => Reply::Json(STATUS_OK, serde_json::to_value(state)?),
                Err(error) => err(STATUS_BAD_REQUEST, error),
            }
        }
        (Method::Post, ["prs", "fix"]) => {
            let request: crate::models::pr_fix_request::PrFixRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            pr_reply(crate::pr_fix::handle_fix(app, request))
        }
        (Method::Get, ["prs", "detail"]) => {
            pr_detail_call(app, pr_query(q), |c, v| prd::handle_detail(c, &v))
        }
        (Method::Get, ["prs", "files"]) => {
            pr_detail_call(app, pr_query(q), |c, v| prd::handle_files(c, &v))
        }
        (Method::Get, ["prs", "file-diff"]) => {
            pr_detail_call(app, pr_query(q), |c, v| prd::handle_file_diff(c, &v))
        }
        (Method::Get, ["prs", "diff"]) => {
            pr_detail_call(app, pr_query(q), |c, v| prd::handle_diff(c, &v))
        }
        (Method::Post, ["prs", "comments"]) => {
            pr_detail_call(app, pr_body(body), prd::handle_comment_create)
        }
        (Method::Patch, ["prs", "comments", id]) => {
            let input = pr_comment_id(id).and_then(|id| pr_body(body).map(|b| (id, b)));
            pr_detail_call(app, input, |c, (id, b)| {
                prd::handle_comment_edit(c, CommentKind::Conversation, id, b)
            })
        }
        (Method::Delete, ["prs", "comments", id]) => {
            let input = pr_comment_id(id).and_then(|id| pr_query(q).map(|v| (id, v)));
            pr_detail_call(app, input, |c, (id, v)| {
                prd::handle_comment_delete(c, CommentKind::Conversation, id, &v)
            })
        }
        (Method::Post, ["prs", "review-comments"]) => {
            pr_detail_call(app, pr_body(body), prd::handle_review_comment_create)
        }
        (Method::Patch, ["prs", "review-comments", id]) => {
            let input = pr_comment_id(id).and_then(|id| pr_body(body).map(|b| (id, b)));
            pr_detail_call(app, input, |c, (id, b)| {
                prd::handle_comment_edit(c, CommentKind::Review, id, b)
            })
        }
        (Method::Delete, ["prs", "review-comments", id]) => {
            let input = pr_comment_id(id).and_then(|id| pr_query(q).map(|v| (id, v)));
            pr_detail_call(app, input, |c, (id, v)| {
                prd::handle_comment_delete(c, CommentKind::Review, id, &v)
            })
        }
        (Method::Get, ["prs", "drafts"]) => {
            pr_detail_call(app, pr_query(q), |c, v| prd::handle_drafts_get(c, &v))
        }
        (Method::Put, ["prs", "drafts"]) => {
            pr_detail_call(app, pr_body(body), prd::handle_drafts_put)
        }
        (Method::Post, ["prs", "review"]) => {
            pr_detail_call(app, pr_body(body), prd::handle_review_submit)
        }
        (Method::Post, ["prs", "viewed"]) => pr_detail_call(app, pr_body(body), prd::handle_viewed),
        (Method::Post, ["prs", "ready"]) => pr_action(app, body, crate::pr_actions::handle_ready),
        (Method::Post, ["prs", "update-branch"]) => {
            pr_action(app, body, crate::pr_actions::handle_update_branch)
        }
        (Method::Post, ["prs", "merge"]) => pr_action(app, body, crate::pr_actions::handle_merge),
        (Method::Post, ["prs", "threads", "reply"]) => {
            pr_action(app, body, crate::pr_actions::handle_thread_reply)
        }
        (Method::Post, ["prs", "threads", "resolve"]) => {
            pr_action(app, body, crate::pr_actions::handle_threads_resolve)
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// Parses a request body, mapping a failure onto the message of a 400.
pub(super) fn pr_body<R: serde::de::DeserializeOwned>(body: Value) -> Result<R, String> {
    parse_body(body).map_err(|error| error.message)
}

/// Reads the PR page query parameters.
pub(super) fn pr_query(
    q: &std::collections::HashMap<String, String>,
) -> Result<PrDetailQuery, String> {
    PrDetailQuery::from_lookup(|key| q.get(key).cloned().filter(|value| !value.is_empty()))
}

/// Parses a numeric comment id from the route.
pub(super) fn pr_comment_id(raw: &str) -> Result<u64, String> {
    prd::parse_comment_id(raw).map_err(|error| error.error.message)
}

/// Parses the request body as `R`, runs the PR action `handler` and maps its result onto a reply.
pub(super) fn pr_action<R: serde::de::DeserializeOwned>(
    app: &App,
    body: Value,
    handler: fn(
        &crate::pr_actions::PrActionContext<'_>,
        R,
    ) -> Result<Value, crate::prs::PrRouteError>,
) -> Reply {
    let request: R = match parse_body(body) {
        Ok(request) => request,
        Err(error) => return api_err(error),
    };
    let ctx = crate::pr_actions::PrActionContext {
        cache: &app.pr_status,
        bus: &app.bus,
        vault_root: &app.vault_root,
    };
    pr_reply(handler(&ctx, request))
}

/// Refreshes a stale squad inbox on its own thread, then tells the viewers it changed.
pub(super) fn spawn_inbox_refresh(app: &Arc<App>) {
    let app = Arc::clone(app);
    thread::spawn(move || {
        if app.squad_prs.refresh_once() {
            app.squad_prs.notify_changed(&app.bus);
        }
    });
}
