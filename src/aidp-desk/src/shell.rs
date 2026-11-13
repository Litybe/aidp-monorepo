//! App chrome: sidebar, top bar, login and unreachable screens, global shortcuts.
use crate::api::{
    keys,
    types::{DispatcherState, InboxEntry, List, Project},
};
use crate::cx::Cx;
use crate::nav::{Nav, NAV_ITEMS};
use crate::realtime::Phase;
use crate::shortcuts::{Chord, Shortcut};
use crate::theme::{self, SIDEBAR_W};
use crate::ui::{self, Tone};
use egui::{Context, RichText};

#[derive(Default)]
pub struct Shell {
    chord: Chord,
    /// Ctrl+K / `/` pressed: a later agent replaces the placeholder modal with the command palette.
    pub palette_open: bool,
    login_token: String,
    login_remember: bool,
}

impl Shell {
    /// Reads this frame's key events. Chords are ignored while a text field has focus (Ctrl+K still works).
    pub fn handle_keys(&mut self, ctx: &Context, nav: &mut Nav) {
        let typing = ctx.wants_keyboard_input();
        let events = ctx.input(|i| (i.time * 1000.0, i.events.clone()));
        let (now, events) = events;
        for e in events {
            let (key, ctrl) = match &e {
                egui::Event::Key {
                    key: egui::Key::K,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => ("k".to_string(), true),
                egui::Event::Text(t) if !typing => (t.clone(), false),
                _ => continue,
            };
            match self.chord.feed(&key, ctrl, now) {
                Some(Shortcut::Palette) => self.palette_open = true,
                Some(Shortcut::Go(r)) => nav.go(r),
                _ => {}
            }
        }
    }

    /// Placeholder modal for the palette hook.
    pub fn palette(&mut self, ctx: &Context) {
        if self.palette_open
            && ui::modal(ctx, "palette", "Palette de commandes", |ui| {
                ui::muted(ui, "Bientôt disponible.")
            })
        {
            self.palette_open = false;
        }
    }

    pub fn sidebar(&mut self, ctx: &Context, cx: &mut Cx) {
        let inbox = cx
            .get::<List<InboxEntry>>(keys::INBOX, "/inbox")
            .data
            .map_or(0, |l| {
                l.0.iter().filter(|e| e.kind != "runningSession").count()
            });
        egui::SidePanel::left("sidebar")
            .exact_width(SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(theme::get().panel)
                    .inner_margin(theme::GAP as i8),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("AIDP Desk")
                        .strong()
                        .size(16.0)
                        .color(theme::get().accent),
                );
                ui.add_space(theme::GAP);
                let section = cx.nav.route.section();
                for item in &NAV_ITEMS {
                    let label = if item.route == crate::nav::Route::Inbox && inbox > 0 {
                        format!("{} ({inbox})", item.label)
                    } else {
                        item.label.to_string()
                    };
                    let hint = item.key.map_or(String::new(), |k| format!("g {k}"));
                    if ui
                        .add_sized(
                            [ui.available_width(), 28.0],
                            egui::SelectableLabel::new(section == item.route, label),
                        )
                        .on_hover_text(hint)
                        .clicked()
                    {
                        cx.go(item.route.clone());
                    }
                }
            });
    }

    pub fn topbar(&mut self, ctx: &Context, cx: &mut Cx) {
        let t = theme::get();
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
        let dispatcher = cx
            .get::<DispatcherState>(keys::DISPATCHER, "/dispatcher")
            .data;
        egui::TopBottomPanel::top("topbar")
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::symmetric(theme::PAD as i8, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if cx.nav.can_back() && ui.button("←").clicked() {
                        cx.back();
                    }
                    ui.label(RichText::new(cx.nav.route.title()).strong());
                    ui.add_space(theme::PAD);
                    let names = projects.as_deref().map(|l| &l.0[..]).unwrap_or(&[]);
                    let shown = cx
                        .project
                        .as_deref()
                        .and_then(|id| names.iter().find(|p| p.id == id))
                        .map_or("Tous les projets", |p| p.name.as_str());
                    egui::ComboBox::from_id_salt("project")
                        .selected_text(shown)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut *cx.project, None, "Tous les projets");
                            for p in names {
                                ui.selectable_value(&mut *cx.project, Some(p.id.clone()), &p.name);
                            }
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (text, tone) = match cx.phase() {
                            Phase::Open => ("Daemon connecté", Tone::Ok),
                            Phase::Connecting => ("Connexion…", Tone::Muted),
                            Phase::Reconnecting => ("Reconnexion…", Tone::Warn),
                            Phase::Unreachable => ("Daemon injoignable", Tone::Danger),
                        };
                        ui::pill(ui, text, tone);
                        if let Some(d) = dispatcher {
                            let (text, tone) = match (d.paused, d.mode.as_str()) {
                                (true, _) | (_, "paused") => ("Dispatcher en pause", Tone::Danger),
                                (_, "waiting") => ("Dispatcher en attente", Tone::Warn),
                                _ => ("Dispatcher actif", Tone::Ok),
                            };
                            ui::pill(ui, text, tone);
                        }
                    });
                });
            });
    }

    /// Token screen. `Some((token, remember))` on submit.
    pub fn login(&mut self, ctx: &Context) -> Option<(String, bool)> {
        let mut out = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui::card(ui, |ui| {
                    ui.set_width(340.0);
                    ui.heading("Connexion");
                    ui::muted(ui, "Le daemon demande un jeton (AIDP_UI_TOKEN).");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.login_token)
                            .password(true)
                            .hint_text("Jeton")
                            .desired_width(f32::INFINITY),
                    );
                    ui.checkbox(&mut self.login_remember, "Se souvenir");
                    let submit = ui
                        .add_enabled(
                            !self.login_token.trim().is_empty(),
                            egui::Button::new("Se connecter"),
                        )
                        .clicked()
                        || (r.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !self.login_token.trim().is_empty());
                    if submit {
                        out = Some((self.login_token.trim().to_string(), self.login_remember));
                        self.login_token.clear();
                    }
                });
            });
        });
        out
    }

    /// "Daemon injoignable" screen; true when "Réessayer" was clicked.
    pub fn unreachable(&mut self, ctx: &Context, url: &str, fetching: bool) -> bool {
        let mut retry = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.3);
                ui.heading("Daemon injoignable");
                ui::muted(ui, url);
                ui.add_space(theme::GAP);
                retry = ui
                    .add_enabled(
                        !fetching,
                        egui::Button::new(if fetching {
                            "Connexion…"
                        } else {
                            "Réessayer"
                        }),
                    )
                    .clicked();
            });
        });
        retry
    }
}
