//! Mode and model changes, forks, checkpoints, rewinds and resumes of a session.

use super::sessions::{live_sharing_cwd, resume_request};
use super::*;
use crate::lenient_body::lenient_body;
use crate::models::resume_request_body::ResumeBody;
use crate::models::session_model_request::SessionModelRequest;
use aidp_gateway_base::models::constants::session_checkpoints as ckpt;

pub(super) fn set_mode(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) if rec.is_automatic() && rec.status.is_live() => {
            err(STATUS_CONFLICT, ckpt::RELAUNCH_BREAKS_RUN)
        }
        Some(rec) => {
            let req: crate::models::set_mode_request::SetModeRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            let target = match req.mode.trim() {
                "plan" => aidp_agents::models::enums::permission_mode::PermissionMode::Plan,
                "build" => aidp_agents::models::enums::permission_mode::PermissionMode::AcceptEdits,
                other => {
                    match aidp_agents::models::enums::permission_mode::PermissionMode::parse(other)
                    {
                        Some(mode) => mode,
                        None => return Ok(err(STATUS_BAD_REQUEST, "mode attendu : plan ou build")),
                    }
                }
            };
            let runner = crate::provider_settings::current_view(app)
                .and_then(|view| {
                    view.providers
                        .into_iter()
                        .find(|p| Some(p.id.as_str()) == rec.provider.as_deref())
                })
                .and_then(|p| p.runner);
            if target == aidp_agents::models::enums::permission_mode::PermissionMode::Plan
                && !crate::launch_defaults::supports_plan(runner)
            {
                return Ok(err(
                    STATUS_CONFLICT,
                    "Mode Plan non disponible pour ce fournisseur.",
                ));
            }
            let custom_prompt = req.prompt.filter(|p| !p.trim().is_empty());
            if rec.permission_mode == target.as_wire_str() && custom_prompt.is_none() {
                return Ok(Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(aidp_api_types::SetModeResponse {
                        session_id: id.to_string(),
                        permission_mode: rec.permission_mode,
                        switched: false,
                        note: None,
                    })?,
                ));
            }
            if rec.session_id_for_resume().is_none() {
                return Ok(err(STATUS_CONFLICT, "Impossible de changer de mode en cours de session : aucun identifiant de reprise fournisseur disponible."));
            }
            let prompt = custom_prompt.unwrap_or_else(|| {
                if target == aidp_agents::models::enums::permission_mode::PermissionMode::Plan {
                    ckpt::MODE_PROMPT_PLAN.to_string()
                } else {
                    ckpt::MODE_PROMPT_BUILD.to_string()
                }
            });
            let change = StartRequest {
                permission_mode: Some(target.as_wire_str().to_string()),
                follow_up: Some(prompt),
                ..Default::default()
            };
            match app.sessions.relaunch(id, change) {
                Ok(_) => Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(aidp_api_types::SetModeResponse {
                        session_id: id.to_string(),
                        permission_mode: target.as_wire_str().to_string(),
                        switched: true,
                        note: Some(
                            if target
                                == aidp_agents::models::enums::permission_mode::PermissionMode::Plan
                            {
                                "Session reprise en mode Plan."
                            } else {
                                "Session reprise en mode Build."
                            }
                            .to_string(),
                        ),
                    })?,
                ),
                Err(error) => api_err(error),
            }
        }
    })
}

pub(super) fn set_model(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) if rec.is_automatic() && rec.status.is_live() => {
            err(STATUS_CONFLICT, ckpt::RELAUNCH_BREAKS_RUN)
        }
        Some(rec) => {
            let asked: SessionModelRequest = lenient_body(&body);
            let pick = |value: Option<String>| {
                value
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            };
            let (model, effort) = (pick(asked.model), pick(asked.effort));
            if model.is_none() && effort.is_none() {
                return Ok(err(STATUS_BAD_REQUEST, "model or effort required"));
            }
            let switched = rec.status.is_live() && rec.session_id_for_resume().is_some();
            let changed = if switched {
                let change = StartRequest {
                    model,
                    effort,
                    follow_up: (rec.status != SessionStatus::Idle)
                        .then(|| ckpt::MODEL_PROMPT.to_string()),
                    ..Default::default()
                };
                app.sessions.relaunch(id, change).map(|_| ())
            } else {
                app.sessions.set_model(id, model, effort)
            };
            if let Err(error) = changed {
                return Ok(api_err(error));
            }
            let rec = app.sessions.get(id).unwrap_or(rec);
            Reply::Json(
                STATUS_OK,
                json!({ "sessionId": id, "model": rec.model, "effort": rec.effort, "restarted": switched }),
            )
        }
    })
}

pub(super) fn fork_session(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let req: crate::models::fork_session_request::ForkSessionRequest =
                match parse_body(body) {
                    Ok(request) => request,
                    Err(error) => return Ok(api_err(error)),
                };
            let supports_fork = app
                .sessions
                .provider_capabilities(rec.provider.as_deref())
                .is_some_and(|c| c.fork);
            if !supports_fork {
                return Ok(err(
                    STATUS_CONFLICT,
                    "Bifurcation non disponible pour ce fournisseur.",
                ));
            }
            if rec.session_id_for_resume().is_none() {
                return Ok(err(
                    STATUS_CONFLICT,
                    "Identifiant de session fournisseur absent pour bifurquer.",
                ));
            }
            if rec.status.is_live() || live_sharing_cwd(app, id, &rec.cwd) {
                return Ok(err(STATUS_CONFLICT, "La session source est active dans ce dossier : terminez-la avant de bifurquer."));
            }
            let prompt = req
                    .prompt
                    .filter(|p| !p.trim().is_empty())
                    .unwrap_or_else(|| match req.turn {
                        Some(turn) => format!("Bifurcation demandée depuis le tour {turn}. Continue à partir de ce contexte."),
                        None => ckpt::FORK_PROMPT_DEFAULT.to_string(),
                    });
            let base_title = rec.display_title(None).unwrap_or(&rec.id);
            let start_req = StartRequest {
                project_id: rec.project_id.clone(),
                engine: Some(ENGINE_PROMPT.to_string()),
                prompt: Some(prompt),
                permission_mode: Some(rec.permission_mode.clone()),
                model: rec.model.clone(),
                effort: rec.effort.clone(),
                max_budget_usd: rec.max_budget_usd,
                resume_from: Some(rec.id.clone()),
                fork_session: true,
                workspace: Some(
                    aidp_gateway_base::models::workspace_request::WorkspaceRequest {
                        kind: aidp_gateway_base::models::enums::workspace_kind::WorkspaceKind::Path,
                        ticket: None,
                        name: None,
                        path: Some(rec.cwd.clone()),
                    },
                ),
                origin: Some(Origin::new(OriginKind::Ui.as_str())),
                auto_close: Some(false),
                title: Some(format!("{base_title} {}", ckpt::FORK_TITLE_SUFFIX)),
                provider: rec.provider.clone(),
                limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
                    mcp_config_id: rec.mcp_config_id.clone(),
                    ..Default::default()
                },
                ..Default::default()
            };
            match app.sessions.start(start_req) {
                    Ok(launched) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(aidp_api_types::ForkSessionResponse {
                            id: launched.id().to_string(),
                            status: launched.status().to_string(),
                            note: req.turn.map(|turn| {
                                format!("Bifurcation lancée via --fork-session (tour {turn} ; Claude CLI bifurque depuis l'état complet du transcript).")
                            }),
                        })?,
                    ),
                    Err(error) => api_err(error),
                }
        }
    })
}

pub(super) fn list_checkpoints(app: &Arc<App>, id: &str) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let cwd = std::path::Path::new(&rec.cwd);
            let (is_worktree, root) = aidp_gateway_sessions::changes::worktree_info(cwd);
            let guard = aidp_gateway_sessions::session_checkpoints::rewind_guard(
                aidp_gateway_sessions::models::rewind_state::RewindState {
                    in_git_repo: root.is_some(),
                    is_worktree,
                    is_live: rec.status.is_live(),
                },
            );
            let provider_caps = app.sessions.provider_capabilities(rec.provider.as_deref());
            let supports_fork = provider_caps.is_some_and(|c| c.fork);
            let has_session_id = rec.session_id_for_resume().is_some();
            let can_fork = supports_fork && has_session_id;
            let fork_blocked_reason = if !supports_fork {
                Some("Bifurcation non disponible pour ce fournisseur.".to_string())
            } else if !has_session_id {
                Some("Identifiant de session fournisseur absent.".to_string())
            } else {
                None
            };
            let provider_supports_conversation_rewind = can_fork;
            let checkpoints = aidp_gateway_sessions::session_checkpoints::list_checkpoints(cwd, id);
            Reply::Json(
                STATUS_OK,
                serde_json::to_value(aidp_api_types::SessionCheckpointsResponse {
                    can_rewind: guard.is_ok(),
                    blocked_reason: guard.err().map(str::to_string),
                    provider_supports_conversation_rewind,
                    can_fork,
                    fork_blocked_reason,
                    checkpoints,
                })?,
            )
        }
    })
}

pub(super) fn rewind_session(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let req: crate::models::rewind_request::RewindRequest = match parse_body(body) {
                Ok(request) => request,
                Err(error) => return Ok(api_err(error)),
            };
            let cwd = std::path::Path::new(&rec.cwd);
            let (is_worktree, root) = aidp_gateway_sessions::changes::worktree_info(cwd);
            if let Err(reason) = aidp_gateway_sessions::session_checkpoints::rewind_guard(
                aidp_gateway_sessions::models::rewind_state::RewindState {
                    in_git_repo: root.is_some(),
                    is_worktree,
                    is_live: rec.status.is_live(),
                },
            ) {
                return Ok(err(STATUS_CONFLICT, reason));
            }
            if live_sharing_cwd(app, id, &rec.cwd) {
                return Ok(err(STATUS_CONFLICT, "Une autre session active partage ce dossier : terminez-la avant de rembobiner ou bifurquer."));
            }
            let checkpoints = aidp_gateway_sessions::session_checkpoints::list_checkpoints(cwd, id);
            let Some(ckpt_found) = checkpoints.into_iter().find(|c| c.turn == req.turn) else {
                return Ok(err(STATUS_NOT_FOUND, "checkpoint introuvable pour ce tour"));
            };
            if let Err(error) = aidp_gateway_sessions::session_checkpoints::create_checkpoint(
                cwd,
                id,
                ckpt::SAFETY_TURN,
                ckpt::SAFETY_LABEL,
            ) {
                return Ok(api_err(error));
            }
            if let Err(error) =
                aidp_gateway_sessions::session_checkpoints::restore_worktree(cwd, &ckpt_found.sha)
            {
                return Ok(api_err(error));
            }
            let (conversation_rewound, note) = match req.mode {
                aidp_api_types::RewindMode::CodeOnly => (false, None),
                aidp_api_types::RewindMode::CodeAndConversation => {
                    if app.sessions.can_fork(&rec) {
                        let change = StartRequest {
                            follow_up: Some(format!(
                                "{} {}.",
                                ckpt::REWIND_FORK_PROMPT_PREFIX,
                                req.turn
                            )),
                            fork_session: true,
                            auto_close: Some(false),
                            ..Default::default()
                        };
                        match app.sessions.relaunch(id, change) {
                                Ok(_) => (true, Some("Fichiers restaurés, la session continue (limite de Claude : il garde tout l'historique, sans troncature au tour exact).".to_string())),
                                Err(error) => return Ok(api_err(error)),
                            }
                    } else {
                        (false, Some("Fichiers restaurés. Conversation non rembobinée : ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.".to_string()))
                    }
                }
            };
            Reply::Json(
                STATUS_OK,
                serde_json::to_value(aidp_api_types::RewindResponse {
                    ok: true,
                    turn: req.turn,
                    sha: ckpt_found.sha,
                    conversation_rewound,
                    note,
                })?,
            )
        }
    })
}

/// Continues a conversation under its own id; a pipeline or workflow session continues in a new chat.
pub(super) fn resume(app: &Arc<App>, id: &str, body: &Value) -> Reply {
    let Some(parent) = app.sessions.get(id) else {
        return err(STATUS_NOT_FOUND, SESSION_NOT_FOUND);
    };
    if parent.engine == ENGINE_PROMPT && !parent.is_automatic() {
        if !parent.status.is_final() {
            let reason =
                aidp_gateway_sessions::models::constants::session_resume::RELAUNCH_NOT_ENDED;
            return err(STATUS_CONFLICT, reason);
        }
        let asked: ResumeBody = lenient_body(body);
        let change = StartRequest {
            follow_up: asked.prompt.filter(|prompt| !prompt.trim().is_empty()),
            permission_mode: asked.permission_mode,
            max_budget_usd: asked.max_budget_usd,
            auto_close: asked.auto_close,
            ..Default::default()
        };
        return match app.sessions.relaunch(id, change) {
            Ok(record) => Reply::Json(STATUS_OK, json!(record)),
            Err(e) => api_err(e),
        };
    }
    match app.sessions.start(resume_request(parent, body)) {
        Ok(l) => Reply::Json(STATUS_OK, l.to_json()),
        Err(e) => api_err(e),
    }
}
