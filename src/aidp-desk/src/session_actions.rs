//! Interrompre / Annuler / Exporter: the three actions of a session, shared by the Agents page and the Activité cards.
use crate::api::keys;
use crate::cx::Cx;
use crate::format::now_ms;
use crate::pages::issue::util::enc;
use crate::session_status::{CANCELLING, RUNNING, STARTING, WAITING_USER};
use crate::store::State;
use crate::ui::{self, Tone};
use egui::Ui;

/// What the daemon accepts: interrupt and cancel answer `409` unless the session is live (interrupt: working or awaiting an answer). Export works for any known session.
#[derive(Debug, PartialEq, Eq)]
pub struct Allowed {
    pub interrupt: bool,
    pub cancel: bool,
}

pub fn allowed(status: &str) -> Allowed {
    Allowed {
        interrupt: matches!(status, RUNNING | WAITING_USER),
        cancel: matches!(status, STARTING | RUNNING | WAITING_USER | CANCELLING),
    }
}

/// `<config dir>/exports/session-<id>.md` (the id is sanitised: it becomes a file name).
pub fn export_path(id: &str) -> std::path::PathBuf {
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    crate::config::sibling("exports").join(format!("session-{safe}.md"))
}

pub fn buttons(ui: &mut Ui, cx: &mut Cx, id: &str, status: &str) {
    let a = allowed(status);
    let base = format!("/sessions/{}", enc(id));
    if a.interrupt {
        cx.action_button(
            ui,
            &format!("interrupt:{id}"),
            "Interrompre",
            &format!("{base}/interrupt"),
            None,
            Some("Tour interrompu"),
        );
    }
    if a.cancel && ui::confirm_button(ui, &format!("cancel:{id}"), "Annuler", Tone::Danger) {
        cx.post(
            &format!("cancel:{id}"),
            &format!("{base}/cancel"),
            None,
            Some("Session annulée"),
        );
        cx.invalidate(keys::SESSIONS);
    }
    export_button(ui, cx, id);
}

/// A click opens a one-shot query (fresh key per click); its answer is written to `export_path`.
fn export_button(ui: &mut Ui, cx: &mut Cx, id: &str) {
    let slot = ui.make_persistent_id(("export", id));
    let armed: Option<String> = ui.data(|d| d.get_temp(slot));
    let label = if armed.is_some() {
        "Exporter …"
    } else {
        "Exporter"
    };
    if ui
        .add_enabled(armed.is_none(), egui::Button::new(label))
        .on_hover_text("Transcript Markdown, enregistré à côté de la configuration")
        .clicked()
    {
        let key = format!("{}/export/{id}/{}", keys::SESSIONS, now_ms() as u64);
        ui.data_mut(|d| d.insert_temp(slot, key));
        ui.ctx().request_repaint();
    }
    let Some(key) = armed else { return };
    let path = format!("/sessions/{}/export.md", enc(id));
    let q = cx
        .store
        .get_with::<String>(&key, move |c| c.get_text(&path));
    match (&q.data, q.state) {
        (Some(md), _) => {
            let file = export_path(id);
            let saved = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|_| std::fs::write(&file, md.as_bytes()));
            match saved {
                Ok(()) => cx.toast_ok(&format!("Exporté : {}", file.display())),
                Err(e) => {
                    ui.ctx().copy_text(md.to_string());
                    cx.toasts
                        .err(&format!("Écriture impossible ({e}) : transcript copié"));
                }
            }
        }
        (None, State::Error) => {
            let msg = q
                .error
                .map_or("Export impossible".into(), |e| e.to_string());
            cx.toasts.err(&msg);
        }
        _ => return,
    }
    ui.data_mut(|d| d.remove_temp::<String>(slot));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_sessions_accept_the_right_actions() {
        let yes = Allowed {
            interrupt: true,
            cancel: true,
        };
        let cancel_only = Allowed {
            interrupt: false,
            cancel: true,
        };
        let no = Allowed {
            interrupt: false,
            cancel: false,
        };
        assert_eq!(allowed("running"), yes);
        assert_eq!(allowed("waiting_user"), yes);
        assert_eq!(allowed("starting"), cancel_only);
        assert_eq!(allowed("cancelling"), cancel_only);
        for s in ["queued", "done", "failed", "cancelled", "orphaned", ""] {
            assert_eq!(allowed(s), no, "{s}");
        }
    }

    #[test]
    fn export_file_name_is_safe() {
        let p = export_path("../a b-1");
        assert_eq!(p.file_name().unwrap(), "session-___a_b-1.md");
    }
}
