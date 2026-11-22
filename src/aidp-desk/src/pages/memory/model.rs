//! « Modèle d'embeddings » card: port of `ModelCard.tsx` + `modelQueries.ts`. Kept fresh by the SSE
//! `memory.model` event (the page applies it, see `MemoryPage::follow_events`), never polled.
use crate::actions::ActionState;
use crate::api::client::ApiError;
use crate::api::keys;
use crate::cx::Cx;
use crate::ui::{self, Tone};
use crate::{format, theme};
use egui::{RichText, Ui};
use serde::Deserialize;
use serde_json::{json, Value};

pub const MODEL_PATH: &str = "/memory/model";
pub const START_ID: &str = "memmodel:start";
pub const STOP_ID: &str = "memmodel:stop";
pub const AUTO_ID: &str = "memmodel:auto";
pub const EMBED_ID: &str = "memmodel:embed";
pub const MODEL_EVENT: &str = "memory.model";
const INSTALL_REPO: &str = "https://huggingface.co/minishlab/potion-multilingual-128M";
const STATES: [&str; 4] = ["stopped", "loading", "running", "error"];

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Chunks {
    pub total: u64,
    pub embedded: u64,
    pub stale: u64,
}

/// `GET /api/memory/model`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MemoryModel {
    pub model: String,
    pub installed: bool,
    pub state: String,
    pub autostart: bool,
    pub dim: Option<u64>,
    pub ram_bytes: Option<u64>,
    pub loaded_at: Option<String>,
    pub error: Option<String>,
    pub chunks: Chunks,
    pub path: String,
}

/// An SSE / action payload that is a full model (same checks as `isMemoryModel`).
pub fn parse_model(v: &Value) -> Option<MemoryModel> {
    let ok = v.get("model").is_some_and(Value::is_string)
        && v.get("installed").is_some_and(Value::is_boolean)
        && v.get("state")
            .and_then(Value::as_str)
            .is_some_and(|s| STATES.contains(&s))
        && v.get("chunks").is_some_and(Value::is_object);
    if ok {
        serde_json::from_value(v.clone()).ok()
    } else {
        None
    }
}

pub fn state_label(s: &str) -> &str {
    match s {
        "stopped" => "Arrêté",
        "loading" => "Chargement…",
        "running" => "Actif",
        "error" => "Erreur",
        o => o,
    }
}

fn state_tone(s: &str) -> Tone {
    match s {
        "loading" => Tone::Warn,
        "running" => Tone::Ok,
        "error" => Tone::Danger,
        _ => Tone::Muted,
    }
}

pub fn install_command(path: &str) -> String {
    format!("git clone {INSTALL_REPO} {path}")
}

/// `512 Mo`, `1,2 Go`.
pub fn format_ram(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= 1024.0 * MB {
        format!("{} Go", format::number(b / (1024.0 * MB), 1))
    } else {
        format!("{} Mo", format::int((b / MB).round() as i64))
    }
}

/// Share of embedded chunks, 0 to 100.
pub fn embedded_percent(embedded: u64, total: u64) -> u32 {
    if total == 0 {
        0
    } else {
        (embedded as f64 / total as f64 * 100.0).round().min(100.0) as u32
    }
}

/// Card state kept by the page.
#[derive(Default)]
pub struct ModelState {
    /// Newest known model (SSE event or action reply); beats the cached GET.
    pub live: Option<MemoryModel>,
    /// Highest `memory.model` event id applied.
    pub seen: u64,
    pub was_fetching: bool,
    pub failed: Option<ApiError>,
    pub embed_started: bool,
    pub copied: bool,
}

impl ModelState {
    /// Applies replies of the model actions and rolls back after a refusal.
    pub fn settle(&mut self, cx: &mut Cx) {
        for id in [START_ID, STOP_ID, AUTO_ID] {
            if let Some(m) = cx.actions.take_result(id).as_ref().and_then(parse_model) {
                self.live = Some(m);
            }
        }
        if cx.actions.take_result(EMBED_ID).is_some() {
            self.embed_started = true;
        }
        let failure = [START_ID, STOP_ID, AUTO_ID, EMBED_ID]
            .into_iter()
            .find_map(|id| match cx.action_state(id) {
                ActionState::Failed(e) => Some(e),
                _ => None,
            });
        if failure.is_some() && failure != self.failed {
            self.live = None;
            cx.invalidate(keys::MEMORY_MODEL);
        }
        self.failed = failure;
    }
}

fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(label).color(theme::get().ink_faint));
    ui.horizontal_wrapped(|ui| add(ui));
    ui.end_row();
}

fn body(ui: &mut Ui, cx: &mut Cx, st: &mut ModelState, m: &MemoryModel) {
    let t = theme::get();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&m.model).monospace());
        ui::pill(ui, state_label(&m.state), state_tone(&m.state));
    });
    if !m.installed {
        ui.label(
            "Le modèle n'est pas installé. Tant qu'il manque, la recherche se rabat sur BM25 et le glossaire.",
        );
        let cmd = install_command(&m.path);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&cmd).monospace());
            if ui
                .button(if st.copied { "Copié" } else { "Copier" })
                .clicked()
            {
                ui.ctx().copy_text(cmd.clone());
                st.copied = true;
            }
        });
    }
    let c = &m.chunks;
    egui::Grid::new("model-rows").num_columns(2).show(ui, |ui| {
        if m.state == "running" {
            if let Some(r) = m.ram_bytes {
                row(ui, "Mémoire vive", |ui| {
                    ui.label(format_ram(r));
                });
            }
        }
        if let Some(d) = m.dim {
            row(ui, "Dimension", |ui| {
                ui.label(d.to_string());
            });
        }
        row(ui, "Chunks vectorisés", |ui| {
            ui.label(format!("{}/{}", c.embedded, c.total));
            if c.stale > 0 {
                ui.label(RichText::new(format!("{} périmés", c.stale)).color(t.running));
            }
            ui.add(
                egui::ProgressBar::new(embedded_percent(c.embedded, c.total) as f32 / 100.0)
                    .desired_width(140.0)
                    .desired_height(8.0)
                    .fill(t.success)
                    .animate(false),
            );
        });
        row(ui, "Chemin", |ui| {
            ui.add(egui::Label::new(RichText::new(&m.path).monospace()).wrap());
        });
        if let Some(l) = m.loaded_at.as_deref() {
            row(ui, "Chargé le", |ui| {
                ui.label(format::datetime_iso(Some(l)));
            });
        }
    });
    if let Some(e) = m.error.as_deref().filter(|e| !e.is_empty()) {
        ui.colored_label(t.failure, e);
    }
    controls(ui, cx, st, m);
}

fn controls(ui: &mut Ui, cx: &mut Cx, st: &mut ModelState, m: &MemoryModel) {
    let pending = |cx: &Cx, id| cx.action_state(id) == ActionState::Pending;
    let loading = m.state == "loading" || pending(cx, START_ID);
    let running = m.state == "running";
    let waiting = m.chunks.total.saturating_sub(m.chunks.embedded);
    ui.horizontal_wrapped(|ui| {
        let can_start = !running && !loading && m.installed;
        if ui
            .add_enabled(can_start, egui::Button::new("Démarrer"))
            .clicked()
        {
            let mut o = m.clone();
            o.state = "loading".into();
            o.error = None;
            st.live = Some(o);
            cx.post(START_ID, &format!("{MODEL_PATH}/start"), None, None);
        }
        let can_stop = m.state != "stopped" && !pending(cx, STOP_ID);
        if ui
            .add_enabled(can_stop, egui::Button::new("Arrêter"))
            .clicked()
        {
            let mut o = m.clone();
            o.state = "stopped".into();
            st.live = Some(o);
            cx.post(STOP_ID, &format!("{MODEL_PATH}/stop"), None, None);
        }
        if running && waiting > 0 {
            let busy = pending(cx, EMBED_ID);
            if ui
                .add_enabled(!busy, egui::Button::new("Vectoriser les chunks en attente"))
                .clicked()
            {
                st.embed_started = false;
                cx.post(EMBED_ID, &format!("{MODEL_PATH}/embed-pending"), None, None);
            }
        }
        let mut auto = m.autostart;
        let busy = pending(cx, AUTO_ID);
        if ui
            .add_enabled(
                !busy,
                egui::Checkbox::new(&mut auto, "Démarrer avec le daemon"),
            )
            .changed()
        {
            cx.patch(
                AUTO_ID,
                MODEL_PATH,
                Some(json!({ "autostart": auto })),
                None,
            );
        }
    });
    if st.embed_started {
        ui::muted(ui, "Vectorisation lancée.");
    }
    if let Some(e) = &st.failed {
        ui.colored_label(theme::get().failure, e.to_string());
    }
}

/// The card; a daemon without the route shows « bientôt disponible ».
pub fn card(ui: &mut Ui, cx: &mut Cx, st: &mut ModelState) {
    let q = cx.get::<MemoryModel>(keys::MEMORY_MODEL, MODEL_PATH);
    if st.was_fetching && !q.fetching {
        st.live = None; // fresh data is at least as new as what we followed
    }
    st.was_fetching = q.fetching;
    st.settle(cx);
    let retry = ui::card(ui, |ui| {
        ui.label(
            RichText::new("Modèle d'embeddings")
                .family(crate::theme::bold_family())
                .size(15.0),
        );
        ui.add_space(4.0);
        let live = st.live.clone();
        ui::query_ui(ui, &q, |ui, fetched| {
            let m = live.as_ref().unwrap_or(fetched);
            body(ui, cx, st, m);
        })
    });
    if retry {
        cx.store.retry(keys::MEMORY_MODEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_progress_install() {
        assert_eq!(format_ram(512 * 1024 * 1024), "512 Mo");
        assert_eq!(format_ram(1_288_490_189), "1,2 Go");
        assert_eq!(embedded_percent(50, 200), 25);
        assert_eq!(embedded_percent(0, 0), 0);
        assert_eq!(embedded_percent(9, 3), 100);
        assert_eq!(
            install_command("/m/potion"),
            format!("git clone {INSTALL_REPO} /m/potion")
        );
    }

    #[test]
    fn payload_validation() {
        let ok = json!({"model":"potion","installed":true,"state":"running","autostart":true,
            "dim":256,"ramBytes":1024,"loadedAt":null,"error":null,
            "chunks":{"total":10,"embedded":4,"stale":1},"path":"/m"});
        let m = parse_model(&ok).unwrap();
        assert_eq!(
            (m.dim, m.chunks.embedded, m.state.as_str()),
            (Some(256), 4, "running")
        );
        assert!(
            parse_model(&json!({"model":"x","installed":true,"state":"weird","chunks":{}}))
                .is_none()
        );
        assert!(parse_model(&json!({"model":"x"})).is_none());
        assert!(parse_model(&Value::Null).is_none());
    }
}
