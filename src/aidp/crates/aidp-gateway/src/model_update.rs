//! Loads model update proposals and triggers the fixed `model_bump.py` script in the background.

use aidp_core::models::process::ProcessSpec;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::models::constants::model_update::*;
use crate::models::enums::model_update_decision::ModelUpdateDecision;
use crate::models::enums::model_update_error::ModelUpdateError;
use crate::models::enums::model_update_status::ModelUpdateStatus;
use crate::models::model_update_proposal::ModelUpdateProposal;
use aidp_gateway_base::models::constants::inbox_urgency::PROPOSAL_URGENCY;
use aidp_gateway_base::models::enums::inbox_action::InboxAction;
use aidp_gateway_base::models::enums::inbox_kind::InboxKind;
use aidp_gateway_base::models::inbox_entry::InboxEntry;
use aidp_util::env::GATEWAY_DIR_ENV;

struct InFlightGuard(Arc<AtomicBool>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn proposal_path(state_dir: &Path) -> PathBuf {
    state_dir.join(PROPOSAL_FILE_NAME)
}

pub fn load_proposal(state_dir: &Path) -> Result<Option<ModelUpdateProposal>, String> {
    aidp_gateway_base::store::read_json_checked(&proposal_path(state_dir))
}

pub fn save_proposal(state_dir: &Path, proposal: &ModelUpdateProposal) -> Result<(), String> {
    aidp_gateway_base::store::write_json(&proposal_path(state_dir), proposal)
        .map_err(|error| error.to_string())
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
                .unwrap_or_else(|| "Échec de l’application.".to_string()),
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
        kind: InboxKind::ModelUpdate,
        action: InboxAction::Decide,
        title: "Nouveau modèle disponible".to_string(),
        detail,
        session_id: None,
        fingerprint: Some(proposal.id.clone()),
        automation_id: None,
        project_id: None,
        project_name: None,
        at: proposal.updated_at.clone(),
        urgency: PROPOSAL_URGENCY,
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
    aidp_gateway_base::hermes_home::find_file(&PathBuf::from(SCRIPTS_DIR).join(SCRIPT_FILE_NAME))
}

fn python_binary() -> Option<PathBuf> {
    aidp_core::program::resolve_program("python")
        .or_else(|| aidp_core::program::resolve_program("python3"))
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

/// Fails a proposal left `applying` by a previous daemon, so that it can be decided again.
pub fn recover_interrupted(state_dir: &Path) {
    mark_failed_if_still_applying(
        state_dir,
        "application interrompue par un redémarrage du daemon".to_string(),
    );
}

fn mark_failed_if_still_applying(state_dir: &Path, message: String) {
    let mut latest = match load_proposal(state_dir) {
        Ok(Some(proposal)) => proposal,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(
                path = %proposal_path(state_dir).display(),
                error = %error,
                "failed to read model update proposal"
            );
            return;
        }
    };
    if latest.status == ModelUpdateStatus::Applying {
        latest.status = ModelUpdateStatus::Failed;
        latest.message = Some(message);
        latest.updated_at = aidp_gateway_base::time::now_iso();
        if let Err(error) = save_proposal(state_dir, &latest) {
            tracing::error!(
                path = %proposal_path(state_dir).display(),
                error = %error,
                "failed to save model update proposal"
            );
        }
    }
}

/// Validates the decision, marks the proposal as applying, and spawns `model_bump.py` off-thread.
pub fn decide(
    state_dir: &Path,
    decision: ModelUpdateDecision,
    map: &BTreeMap<String, String>,
    in_flight: Arc<AtomicBool>,
) -> Result<ModelUpdateProposal, ModelUpdateError> {
    if in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(ModelUpdateError::AlreadyRunning);
    }
    let guard = InFlightGuard(Arc::clone(&in_flight));
    let mut proposal = load_proposal(state_dir)
        .map_err(ModelUpdateError::Io)?
        .ok_or(ModelUpdateError::NotFound)?;
    if proposal.status == ModelUpdateStatus::Applying {
        return Err(ModelUpdateError::AlreadyRunning);
    }
    if !proposal.status.is_active() {
        return Err(ModelUpdateError::AlreadyDecided);
    }
    if decision == ModelUpdateDecision::Apply {
        validate_map(&proposal, map)?;
    }
    let script = script_path().ok_or_else(|| {
        ModelUpdateError::Unavailable("script model_bump.py introuvable".to_string())
    })?;
    let python = python_binary().ok_or_else(|| {
        ModelUpdateError::Unavailable("exécutable python introuvable".to_string())
    })?;
    proposal.status = ModelUpdateStatus::Applying;
    proposal.message = None;
    proposal.updated_at = aidp_gateway_base::time::now_iso();
    save_proposal(state_dir, &proposal).map_err(ModelUpdateError::Io)?;
    let args = build_args(&script, decision, map);
    let dir = state_dir.to_path_buf();
    let runner = aidp_core::host_runner::current();
    std::thread::spawn(move || {
        let _guard = guard;
        let mut spec = ProcessSpec::new(python.to_string_lossy()).args(args);
        spec.envs.insert(
            GATEWAY_DIR_ENV.to_string(),
            dir.to_string_lossy().into_owned(),
        );
        let result = runner.output(&spec);
        match result {
            Err(error) => {
                mark_failed_if_still_applying(
                    &dir,
                    format!("échec du lancement du script model_bump.py : {error}"),
                );
            }
            Ok(output) if !output.status.success() => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let detail = stderr.trim();
                let msg = if detail.is_empty() {
                    format!("{SCRIPT_EXIT_PREFIX}{}", output.status)
                } else {
                    format!("{SCRIPT_EXIT_PREFIX}{detail}")
                };
                mark_failed_if_still_applying(&dir, msg);
            }
            Ok(_) => {}
        }
    });
    Ok(proposal)
}

#[cfg(test)]
#[path = "../tests/unit/model_update_tests.rs"]
mod tests;
