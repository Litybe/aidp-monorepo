//! Launch presets: saved session-start configurations replayed by the CLI or the viewer.
//! File plumbing mirrors `projects.rs`; upsert semantics mirror `automations.rs::upsert`.

use crate::lenient_body::lenient_body;
use crate::models::preset_input::PresetInput;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::ids::new_id;
use aidp_gateway_base::models::enums::engine::Engine;
use aidp_gateway_base::models::enums::launched_run::LaunchedRun;
use aidp_gateway_base::models::enums::origin_kind::OriginKind;
use aidp_gateway_base::models::enums::store_error::StoreError;
use aidp_gateway_base::models::{origin::Origin, start_request::StartRequest};
use aidp_gateway_base::store::{
    document_error_of, ensure_writable, load_list, save_document, UnreadableDocument,
};
use aidp_gateway_base::time::now_iso;
use aidp_gateway_runs::launcher::RunLauncher;
use aidp_util::carried_error::CarriedError;
use aidp_util::sync::lock;
use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const PRESETS_FILE: &str = "presets.json";
pub(crate) const NOT_FOUND_MESSAGE: &str = "preset not found";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub project_id: String,
    pub template_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Absent means native; "v7" or "workflow" keeps the legacy session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<Engine>,
    /// Auto-approves every gate of the native run.
    #[serde(default)]
    pub autonomous: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub struct Presets {
    file: PathBuf,
    load_error: Option<String>,
    list: Mutex<Vec<Preset>>,
    bus: Arc<Bus>,
}

/// The trimmed text of a field, `None` when nothing is left.
fn trimmed(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// The unreadable-document report of `presets.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<Vec<Preset>>(state_dir, PRESETS_FILE)
}

impl Presets {
    pub fn load(dir: &Path, bus: Arc<Bus>) -> Self {
        let file = dir.join(PRESETS_FILE);
        let (list, load_error): (Vec<Preset>, _) = load_list(&file);
        Presets {
            file,
            load_error,
            list: Mutex::new(list),
            bus,
        }
    }

    pub fn list(&self) -> Vec<Preset> {
        lock(&self.list).clone()
    }

    pub fn get(&self, id: &str) -> Option<Preset> {
        lock(&self.list).iter().find(|p| p.id == id).cloned()
    }

    /// Create or update from a JSON document (a non-empty `id` ⇒ update).
    pub fn upsert(&self, input: Value) -> anyhow::Result<Preset> {
        ensure_writable(&self.file, self.load_error.as_deref())?;
        let input: PresetInput = lenient_body(&input);
        let id = input.id.filter(|s| !s.is_empty());
        let existing = id.as_deref().and_then(|i| self.get(i));
        let name = trimmed(input.name).ok_or_else(|| anyhow!("name is required"))?;
        let project_id =
            trimmed(input.project_id).ok_or_else(|| anyhow!("projectId is required"))?;
        let template_id =
            trimmed(input.template_id).ok_or_else(|| anyhow!("templateId is required"))?;
        let target = trimmed(input.target);
        let inputs = input.inputs;
        let permission_mode = trimmed(input.permission_mode);
        let model = trimmed(input.model);
        let effort = trimmed(input.effort);
        let engine = trimmed(input.engine)
            .map(|name| Engine::parse(&name).ok_or_else(|| anyhow!("engine is invalid")))
            .transpose()?;
        let autonomous = input.autonomous;
        let now = now_iso();
        let p = Preset {
            id: existing
                .as_ref()
                .map(|e| e.id.clone())
                .or(id)
                .unwrap_or_else(new_id),
            name,
            project_id,
            template_id,
            target,
            inputs,
            permission_mode,
            model,
            effort,
            engine,
            autonomous,
            created_at: existing
                .as_ref()
                .map(|e| e.created_at.clone())
                .unwrap_or_else(|| now.clone()),
            updated_at: now,
        };
        {
            let mut l = lock(&self.list);
            let mut next = l.clone();
            if let Some(pos) = next.iter().position(|x| x.id == p.id) {
                next[pos] = p.clone();
            } else {
                next.push(p.clone());
            }
            save_document(&self.file, self.load_error.as_deref(), &next)
                .map_err(|error| anyhow::Error::new(CarriedError::new(error)))?;
            *l = next;
        }
        self.bus
            .emit("preset.saved", json!({ "presetId": p.id, "name": p.name }));
        Ok(p)
    }

    /// False when no preset has this id; a preset that cannot be saved as removed stays.
    pub fn remove(&self, id: &str) -> Result<bool, StoreError> {
        let mut l = lock(&self.list);
        let mut next = l.clone();
        next.retain(|p| p.id != id);
        let removed = next.len() != l.len();
        if removed {
            save_document(&self.file, self.load_error.as_deref(), &next)?;
            *l = next;
        }
        Ok(removed)
    }

    /// The launch request of a preset; its engine decides native or legacy.
    pub fn start_request(preset: &Preset) -> StartRequest {
        StartRequest {
            project_id: preset.project_id.clone(),
            engine: preset.engine.map(|engine| engine.as_str().to_string()),
            template_id: Some(preset.template_id.clone()),
            target: preset.target.clone(),
            inputs: preset.inputs.clone(),
            permission_mode: preset.permission_mode.clone(),
            model: preset.model.clone(),
            effort: preset.effort.clone(),
            origin: Some(Origin {
                kind: OriginKind::Preset.as_str().to_string(),
                r#ref: Some(preset.id.clone()),
                label: Some(preset.name.clone()),
            }),
            ..Default::default()
        }
    }

    /// Starts a preset through the launcher: native unless its engine names the legacy path.
    pub fn start(&self, launcher: &RunLauncher, id: &str) -> anyhow::Result<LaunchedRun> {
        let preset = self.get(id).ok_or_else(|| {
            aidp_core::domain_error::DomainError::NotFound(NOT_FOUND_MESSAGE.to_string())
        })?;
        launcher.launch(Self::start_request(&preset), preset.autonomous)
    }
}

#[cfg(test)]
#[path = "../tests/unit/presets_tests.rs"]
mod tests;
