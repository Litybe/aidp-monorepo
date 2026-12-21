//! Loads model update proposals and triggers the fixed `model_bump.py` script in the background.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::inbox::InboxEntry;
use crate::models::constants::model_update::*;
use crate::models::enums::inbox_action::InboxAction;
use crate::models::enums::inbox_kind::InboxKind;
use crate::models::enums::model_update_decision::ModelUpdateDecision;
use crate::models::enums::model_update_error::ModelUpdateError;
use crate::models::enums::model_update_status::ModelUpdateStatus;
use crate::models::model_update_proposal::ModelUpdateProposal;

static IN_FLIGHT: AtomicBool = AtomicBool::new(false);

struct InFlightGuard(Arc<AtomicBool>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn proposal_path(state_dir: &Path) -> PathBuf {
    state_dir.join(PROPOSAL_FILE_NAME)
}

pub fn load_proposal(state_dir: &Path) -> Option<ModelUpdateProposal> {
    let raw = fs::read_to_string(proposal_path(state_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_proposal(state_dir: &Path, proposal: &ModelUpdateProposal) -> Result<(), String> {
    let path = proposal_path(state_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec_pretty(proposal).map_err(|error| error.to_string())?;
    fs::write(&tmp, body).map_err(|error| error.to_string())?;
    fs::rename(&tmp, &path).map_err(|error| error.to_string())
}

/// Builds the inbox entry for an active proposal; returns `None` once applied or ignored.
pub fn inbox_entry(proposal: &ModelUpdateProposal) -> Option<InboxEntry> {
    if !proposal.status.is_active() {
        return None;
    }
    let detail = match proposal.status {
        ModelUpdateStatus::Applying => Some(APPLYING_DETAIL.to_string()),
        ModelUpdateStatus::Failed => Some(
            proposal
                .message
                .clone()
                .filter(|msg| !msg.trim().is_empty())
                .unwrap_or_else(|| FAILED_DETAIL_FALLBACK.to_string()),
        ),
        ModelUpdateStatus::Pending => {
            let mut parts: Vec<String> = proposal
                .changes
                .iter()
                .map(|change| format!("{} → {}", change.old, change.new))
                .collect();
            for codename in &proposal.codenames {
                parts.push(codename.id.clone());
            }
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        ModelUpdateStatus::Applied | ModelUpdateStatus::Ignored => return None,
    };
    Some(InboxEntry {
        kind: InboxKind::ModelUpdate.as_str().to_string(),
        action: InboxAction::Decide.as_str().to_string(),
        title: DEFAULT_TITLE.to_string(),
        detail,
        session_id: None,
        fingerprint: Some(proposal.id.clone()),
        automation_id: None,
        project_id: None,
        project_name: None,
        at: proposal.updated_at.clone(),
        urgency: INBOX_URGENCY,
    })
}

/// Checks that every `old -> new` override selects a codename and one of its replaceable ids.
pub fn validate_map(
    proposal: &ModelUpdateProposal,
    map: &BTreeMap<String, String>,
) -> Result<(), ModelUpdateError> {
    for (old_id, new_id) in map {
        let allowed = proposal
            .codenames
            .iter()
            .find(|codename| codename.id == *new_id)
            .is_some_and(|codename| codename.replaceable.iter().any(|item| item == old_id));
        if !allowed {
            return Err(ModelUpdateError::InvalidMap);
        }
    }
    Ok(())
}

pub fn script_path() -> Option<PathBuf> {
    let local = std::env::var_os(LOCAL_APP_DATA_ENV).map(|dir| PathBuf::from(dir).join(HERMES_DIR));
    let home = std::env::var_os(USER_PROFILE_ENV)
        .or_else(|| std::env::var_os(HOME_ENV))
        .map(|dir| PathBuf::from(dir).join(HERMES_HOME_DIR));
    [local, home]
        .into_iter()
        .flatten()
        .map(|dir| dir.join(SCRIPTS_DIR).join(SCRIPT_FILE_NAME))
        .find(|path| path.is_file())
}

fn python_binary() -> Option<PathBuf> {
    aidp_core::program::resolve_program(PYTHON_PROGRAM)
        .or_else(|| aidp_core::program::resolve_program(PYTHON3_PROGRAM))
}

fn build_args(
    script: &Path,
    decision: ModelUpdateDecision,
    map: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut args = vec![script.to_string_lossy().to_string()];
    match decision {
        ModelUpdateDecision::Apply => {
            args.push(APPLY_ARG.to_string());
            for (old_id, new_id) in map {
                args.push(MAP_FLAG.to_string());
                args.push(format!("{old_id}={new_id}"));
            }
        }
        ModelUpdateDecision::Ignore => {
            args.push(IGNORE_ARG.to_string());
        }
    }
    args
}

fn mark_failed_if_still_applying(state_dir: &Path, message: String) {
    let Some(mut latest) = load_proposal(state_dir) else {
        return;
    };
    if latest.status == ModelUpdateStatus::Applying {
        latest.status = ModelUpdateStatus::Failed;
        latest.message = Some(message);
        latest.updated_at = crate::time::now_iso();
        let _ = save_proposal(state_dir, &latest);
    }
}

/// Validates the decision, marks the proposal as applying, and spawns `model_bump.py` off-thread.
pub fn decide(
    state_dir: &Path,
    decision: ModelUpdateDecision,
    map: &BTreeMap<String, String>,
    in_flight: Arc<AtomicBool>,
) -> Result<ModelUpdateProposal, ModelUpdateError> {
    let mut proposal = load_proposal(state_dir).ok_or(ModelUpdateError::NotFound)?;
    if proposal.status == ModelUpdateStatus::Applying {
        return Err(ModelUpdateError::AlreadyRunning);
    }
    if !proposal.status.is_active() {
        return Err(ModelUpdateError::AlreadyDecided);
    }
    if decision == ModelUpdateDecision::Apply {
        validate_map(&proposal, map)?;
    }
    let script = script_path()
        .ok_or_else(|| ModelUpdateError::Unavailable(SCRIPT_MISSING_MESSAGE.to_string()))?;
    let python = python_binary()
        .ok_or_else(|| ModelUpdateError::Unavailable(PYTHON_MISSING_MESSAGE.to_string()))?;
    if in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(ModelUpdateError::AlreadyRunning);
    }
    let guard = InFlightGuard(Arc::clone(&in_flight));
    proposal.status = ModelUpdateStatus::Applying;
    proposal.message = None;
    proposal.updated_at = crate::time::now_iso();
    save_proposal(state_dir, &proposal).map_err(ModelUpdateError::Io)?;
    let args = build_args(&script, decision, map);
    let dir = state_dir.to_path_buf();
    std::thread::spawn(move || {
        let _guard = guard;
        let result = Command::new(python)
            .args(&args)
            .env(GATEWAY_DIR_ENV, &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn();
        match result {
            Err(error) => {
                mark_failed_if_still_applying(&dir, format!("{SPAWN_FAILED_MESSAGE} : {error}"));
            }
            Ok(mut child) => match child.wait() {
                Err(error) => {
                    mark_failed_if_still_applying(
                        &dir,
                        format!("{SPAWN_FAILED_MESSAGE} : {error}"),
                    );
                }
                Ok(status) if !status.success() => {
                    let mut stderr = String::new();
                    if let Some(mut pipe) = child.stderr.take() {
                        let _ = pipe.read_to_string(&mut stderr);
                    }
                    let detail = stderr.trim();
                    let msg = if detail.is_empty() {
                        format!("{SCRIPT_EXIT_PREFIX}{status}")
                    } else {
                        format!("{SCRIPT_EXIT_PREFIX}{detail}")
                    };
                    mark_failed_if_still_applying(&dir, msg);
                }
                Ok(_) => {}
            },
        }
    });
    Ok(proposal)
}

/// Process-wide guard preventing concurrent `model_bump.py` runs outside a shared `App`.
pub fn process_in_flight() -> &'static AtomicBool {
    &IN_FLIGHT
}

#[cfg(test)]
#[path = "../tests/unit/model_update_tests.rs"]
mod tests;
