//! Automations, webhooks and launch presets.

use super::*;
use crate::presets::NOT_FOUND_MESSAGE;
use aidp_util::carried_error::CarriedError;

const DEFAULT_RUNS_LIMIT: usize = 50;

pub(super) const HMAC_PREFIX: &str = "sha256=";
pub(super) const AUTOMATION_NOT_FOUND: &str = "automation not found";

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        q,
        body,
        creds,
    } = request;
    let qn = |key: &str, default: usize| number_param(q, key, default);
    Ok(match (method.clone(), segs) {
        (Method::Get, ["automations"]) => Reply::Json(STATUS_OK, json!(app.automations.list())),
        (Method::Post, ["automations"]) => match app.automations.upsert(body) {
            Ok(a) => Reply::Json(STATUS_OK, json!(a)),
            Err(e) => api_err(e),
        },
        (Method::Put, ["automations", id]) => match app.automations.get(id) {
            None => err(STATUS_NOT_FOUND, AUTOMATION_NOT_FOUND),
            Some(cur) => {
                if !(body.is_object() || body.is_null()) {
                    return Ok(api_err(invalid_body("expected a JSON object")));
                }
                let mut merged = serde_json::to_value(&cur)?;
                if let (Some(m), Some(b)) = (merged.as_object_mut(), body.as_object()) {
                    for (k, v) in b {
                        m.insert(k.clone(), v.clone());
                    }
                }
                merged["id"] = json!(cur.id);
                match app.automations.upsert(merged) {
                    Ok(a) => Reply::Json(STATUS_OK, json!(a)),
                    Err(e) => api_err(e),
                }
            }
        },
        (Method::Delete, ["automations", id]) => match app.automations.delete(id) {
            Ok(true) => ok(),
            Ok(false) => err(STATUS_NOT_FOUND, AUTOMATION_NOT_FOUND),
            Err(e) => api_err(anyhow::Error::new(CarriedError::new(e))),
        },
        (Method::Post, ["automations", id, "run"]) => match app.automations.get(id) {
            None => err(STATUS_NOT_FOUND, AUTOMATION_NOT_FOUND),
            Some(_) => {
                match app.automations.run_now(
                    id,
                    OriginKind::Ui.as_str(),
                    json!({ "payload": body }),
                ) {
                    Ok(r) => Reply::Json(STATUS_OK, json!(r)),
                    Err(e) => api_err(e),
                }
            }
        },
        (Method::Post, ["automations", id, "test"]) => {
            match app.automations.test_automation(id, body) {
                Ok(v) => Reply::Json(STATUS_OK, v),
                Err(e) => err(STATUS_NOT_FOUND, e),
            }
        }
        (Method::Get, ["automations", id, "runs"]) => {
            Reply::Json(STATUS_OK, json!(app.automations.list_runs(Some(id), 50)))
        }
        (Method::Get, ["automation-runs"]) => Reply::Json(
            STATUS_OK,
            json!(app
                .automations
                .list_runs(None, qn(QUERY_LIMIT, DEFAULT_RUNS_LIMIT))),
        ),

        (Method::Post, ["hooks", id]) => {
            if app.hook_token.is_empty() {
                return Ok(err(
                    STATUS_UNAVAILABLE,
                    "webhooks disabled: set AIDP_HOOK_TOKEN",
                ));
            }
            let authed = if creds.hub_sig.is_empty() {
                ct_eq(&creds.bearer(), &app.hook_token)
            } else {
                let expected = format!(
                    "{HMAC_PREFIX}{}",
                    hmac_sha256_hex(app.hook_token.as_bytes(), creds.raw_body)
                );
                ct_eq(creds.hub_sig, &expected)
            };
            if !authed {
                return Ok(err(STATUS_UNAUTHORIZED, UNAUTHORIZED_MESSAGE));
            }
            if let Some(engine) = app.flows.as_ref() {
                aidp_gateway_flows::flows::recovery::wake_from_webhook(engine, &body);
            }
            for (repo, number) in
                aidp_gateway_flows::prs::pr_targets_from_webhook(creds.github_event, &body)
            {
                app.pr_status.invalidate(&app.bus, &repo, number);
            }
            if crate::squad_prs::is_inbox_event(creds.github_event) {
                app.squad_prs.invalidate(&app.bus);
                spawn_attention_pass(app);
            }
            if let Some((repo, sha)) =
                aidp_gateway_flows::prs::status_target_from_webhook(creds.github_event, &body)
            {
                app.pr_status.invalidate_by_sha(&app.bus, &repo, &sha);
            }
            if !creds.github_event.is_empty() {
                app.automations.handle_github(creds.github_event, &body);
            }
            match app.automations.handle_webhook(id, body) {
                Ok(r) => Reply::Json(
                    STATUS_OK,
                    json!({ "ok": true, "runId": r.id, "sessionId": r.session_id, "status": r.status }),
                ),
                Err(e) => api_err(e),
            }
        }

        (Method::Get, ["presets"]) => Reply::Json(STATUS_OK, json!(app.presets.list())),
        (Method::Post, ["presets"]) => match app.presets.upsert(body) {
            Ok(p) => Reply::Json(STATUS_OK, json!(p)),
            Err(e) => api_err(e),
        },
        (Method::Delete, ["presets", id]) => match app.presets.remove(id) {
            Ok(true) => ok(),
            Ok(false) => err(STATUS_NOT_FOUND, NOT_FOUND_MESSAGE),
            Err(error) => api_err(anyhow::Error::new(
                aidp_util::carried_error::CarriedError::new(error),
            )),
        },
        (Method::Post, ["presets", id, "start"]) => match app.presets.start(&app.launcher, id) {
            Ok(launched) => launched_reply(launched),
            Err(e) => api_err(e),
        },

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// Records attention events from the squad cache.
pub(super) fn attention_pass(app: &App) {
    crate::squad_prs::refresh_attention(
        &app.squad_prs,
        &app.pr_marks,
        &app.pr_attention,
        &app.bus,
        &app.pr_status,
    );
}

/// Runs an attention pass on its own thread; the cache fetch may take seconds. A burst of webhooks
/// gets one running pass and one more after it.
pub(super) fn spawn_attention_pass(app: &Arc<App>) {
    if !app.pr_attention.passes.request() {
        return;
    }
    let app = Arc::clone(app);
    thread::spawn(move || app.pr_attention.passes.run(|| attention_pass(&app)));
}
