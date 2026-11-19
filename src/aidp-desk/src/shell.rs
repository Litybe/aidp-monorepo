//! App chrome: sidebar, top bar, login and unreachable screens, global shortcuts.
use crate::api::{
    keys,
    types::{
        DispatcherBudget, DispatcherState, InboxEntry, List, Project, RateLimitSnapshot, Ticket,
    },
};
use crate::cx::{Cx, Request};
use crate::nav::{Nav, Route, NAV_ITEMS};
use crate::palette::Palette;
use crate::realtime::Phase;
use crate::run_dialog::RunDialog;
use crate::shortcuts::{Chord, Shortcut};
use crate::theme::{self, SIDEBAR_W};
use crate::ui::{self, gauge, Tone};
use egui::{Context, Response, RichText, Ui};

const RUNNING_SHOWN: usize = 6;

fn icon_of(r: &crate::nav::Route) -> &'static str {
    use crate::nav::Route;
    match r {
        Route::Home => "\u{2302}",
        Route::Board => "\u{25a4}",
        Route::Agents => "\u{25b6}",
        Route::Sessions => "\u{21ba}",
        Route::Inbox => "\u{2709}",
        Route::Unity => "\u{25c8}",
        Route::Budget => "\u{25d4}",
        Route::Memory => "\u{270e}",
        Route::Art => "\u{2756}",
        Route::Settings => "\u{2699}",
        Route::Terminal => "\u{276f}",
        Route::Issue(_) => "",
    }
}

fn row_frame(ui: &mut Ui, h: f32, selected: bool) -> (egui::Rect, Response) {
    let t = theme::get();
    let (rect, r) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let fill = if selected {
        t.selected
    } else if r.hovered() {
        t.raised
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, theme::RADIUS_BTN, fill);
    (rect, r)
}

fn nav_row(
    ui: &mut Ui,
    icon: &str,
    label: &str,
    selected: bool,
    badge: Option<String>,
) -> Response {
    let t = theme::get();
    let (rect, r) = row_frame(ui, theme::NAV_ROW_H, selected);
    let color = if selected { t.ink } else { t.ink_muted };
    let p = ui.painter();
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 20.0, cy),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(14.0),
        if selected { t.accent } else { t.ink_faint },
    );
    p.text(
        egui::pos2(rect.left() + 38.0, cy),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(theme::SIZE_BODY),
        color,
    );
    if let Some(b) = badge {
        let g = p.layout_no_wrap(
            b,
            egui::FontId::proportional(theme::SIZE_SMALL),
            t.on_accent,
        );
        let pill = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 16.0, cy),
            egui::vec2((g.size().x + 10.0).max(18.0), 16.0),
        );
        p.rect_filled(pill, 8.0, t.accent);
        p.galley(pill.center() - g.size() / 2.0, g, t.on_accent);
    }
    r
}

fn run_row(ui: &mut Ui, key: &str, summary: &str) -> Response {
    let t = theme::get();
    let (rect, r) = row_frame(ui, 26.0, false);
    let p = ui.painter();
    let cy = rect.center().y;
    p.circle_filled(egui::pos2(rect.left() + 14.0, cy), 3.0, t.accent);
    let font = egui::FontId::proportional(theme::SIZE_SMALL);
    let kg = p.layout_no_wrap(key.to_string(), font.clone(), t.ink_soft);
    let kw = kg.size().x;
    p.galley(
        egui::pos2(rect.left() + 26.0, cy - kg.size().y / 2.0),
        kg,
        t.ink_soft,
    );
    let room = (rect.width() - 26.0 - kw - 14.0).max(0.0);
    let mut job = egui::text::LayoutJob::simple_singleline(summary.to_string(), font, t.ink_faint);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let sg = p.layout_job(job);
    p.galley(
        egui::pos2(rect.left() + 26.0 + kw + 6.0, cy - sg.size().y / 2.0),
        sg,
        t.ink_faint,
    );
    r.on_hover_text(format!("{key} {summary}"))
}

fn logout_row(ui: &mut Ui) -> bool {
    let t = theme::get();
    let (rect, r) = row_frame(ui, theme::NAV_ROW_H, false);
    let p = ui.painter();
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 20.0, cy),
        egui::Align2::CENTER_CENTER,
        "\u{23fb}",
        egui::FontId::proportional(14.0),
        t.ink_faint,
    );
    p.text(
        egui::pos2(rect.left() + 38.0, cy),
        egui::Align2::LEFT_CENTER,
        "Déconnexion",
        egui::FontId::proportional(theme::SIZE_BODY),
        if r.hovered() { t.failure } else { t.ink_muted },
    );
    r.clicked()
}

fn palette_field(ui: &mut Ui) -> Response {
    let t = theme::get();
    let (rect, r) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());
    let p = ui.painter();
    p.rect(
        rect,
        theme::RADIUS,
        t.canvas,
        egui::Stroke::new(1.0, if r.hovered() { t.line_strong } else { t.line }),
        egui::StrokeKind::Inside,
    );
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 14.0, cy),
        egui::Align2::CENTER_CENTER,
        "\u{2315}",
        egui::FontId::proportional(14.0),
        t.ink_faint,
    );
    p.text(
        egui::pos2(rect.left() + 28.0, cy),
        egui::Align2::LEFT_CENTER,
        "Rechercher…",
        egui::FontId::proportional(theme::SIZE_BODY),
        t.ink_faint,
    );
    p.text(
        egui::pos2(rect.right() - 8.0, cy),
        egui::Align2::RIGHT_CENTER,
        "Ctrl K",
        egui::FontId::proportional(theme::SIZE_SMALL),
        t.ink_faint,
    );
    r.on_hover_text("Palette de commandes (Ctrl+K)")
}

/// Ctrl+\ split right, Ctrl+Shift+\ split down, Ctrl+Shift+W close, Ctrl+Shift+M maximize/restore, Ctrl+Shift+T new tab,
/// Ctrl+PageDown / Ctrl+PageUp next / previous tab, Ctrl+Alt+arrows move the focus.
fn pane_shortcut(key: egui::Key, m: &egui::Modifiers) -> Option<crate::panes::PaneCmd> {
    use crate::panes::{Dir, PaneCmd, Side};
    use egui::Key;
    Some(match key {
        Key::Backslash if m.shift => PaneCmd::Split(Dir::Down),
        Key::Backslash => PaneCmd::Split(Dir::Right),
        Key::W if m.shift => PaneCmd::Close,
        Key::M if m.shift => PaneCmd::Maximize,
        Key::T if m.shift && !m.alt => PaneCmd::NewTab,
        Key::PageDown if !m.shift && !m.alt => PaneCmd::NextTab,
        Key::PageUp if !m.shift && !m.alt => PaneCmd::PrevTab,
        Key::ArrowLeft if m.alt => PaneCmd::Focus(Side::Left),
        Key::ArrowRight if m.alt => PaneCmd::Focus(Side::Right),
        Key::ArrowUp if m.alt => PaneCmd::Focus(Side::Up),
        Key::ArrowDown if m.alt => PaneCmd::Focus(Side::Down),
        _ => return None,
    })
}

#[derive(Default)]
pub struct Shell {
    chord: Chord,
    /// Ctrl+K, `/` or `?` pressed.
    pub palette_open: bool,
    palette: Palette,
    run: Option<RunDialog>,
    run_seq: u64,
    login_token: String,
    login_remember: bool,
    /// Number of panes (the close button only shows with 2 or more).
    pub panes: usize,
    /// Pane commands raised by shortcuts this frame.
    pub pane_cmds: Vec<crate::panes::PaneCmd>,
}

impl Shell {
    /// Opens a dialog asked through `Cx` (`open_run_dialog`, `open_ticket_run_dialog`).
    pub fn open(&mut self, r: Request) {
        self.run_seq += 1;
        self.run = match r {
            Request::NewRun => Some(RunDialog::new(None, self.run_seq)),
            Request::TicketRun(k) => Some(RunDialog::new(Some(k), self.run_seq)),
            _ => self.run.take(),
        };
        self.palette_open = false;
    }

    /// Reads this frame's key events. Chords are ignored while a text field has focus or a dialog is open
    /// (Ctrl+K still works).
    pub fn handle_keys(&mut self, ctx: &Context, nav: &mut Nav) {
        let typing = ctx.wants_keyboard_input() || self.run.is_some() || self.palette_open;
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
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => {
                    if let Some(c) = pane_shortcut(*key, modifiers) {
                        self.pane_cmds.push(c);
                    }
                    continue;
                }
                egui::Event::Text(t) if !typing => (t.clone(), false),
                _ => continue,
            };
            let shortcut = if key == "?" {
                Some(Shortcut::Palette)
            } else {
                self.chord.feed(&key, ctrl, now)
            };
            match shortcut {
                Some(Shortcut::Palette) => {
                    if !self.palette_open {
                        self.palette.reset();
                    }
                    self.palette_open = true;
                    self.run = None;
                }
                Some(Shortcut::Go(r)) => nav.go(r),
                _ => {}
            }
        }
        // Runs before the pages: a chord handled here must not also reach the focused PTY.
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                !matches!(e, egui::Event::Key { key, modifiers, .. }
                    if modifiers.command && pane_shortcut(*key, modifiers).is_some())
            })
        });
    }

    /// Command palette and run dialogs, drawn over the page.
    pub fn overlays(&mut self, ctx: &Context, cx: &mut Cx) {
        if self.palette_open && self.palette.show(ctx, cx) {
            self.palette_open = false;
        }
        if let Some(d) = &mut self.run {
            if d.show(ctx, cx) {
                self.run = None;
            }
        }
    }

    pub fn sidebar(&mut self, ctx: &Context, cx: &mut Cx) {
        let t = theme::get();
        let inbox = cx
            .get::<List<InboxEntry>>(keys::INBOX, "/inbox")
            .data
            .map_or(0, |l| {
                l.0.iter().filter(|e| e.kind != "runningSession").count()
            });
        let running: Vec<(String, String)> = cx
            .get::<List<Ticket>>(keys::TICKET_LIST, "/tickets")
            .data
            .map(|l| {
                l.0.iter()
                    .filter(|t| {
                        t.flow_summary
                            .as_ref()
                            .is_some_and(|f| f.status == "running")
                            || t.status == "in-progress"
                    })
                    .take(RUNNING_SHOWN)
                    .map(|t| (t.key.clone(), t.summary.clone()))
                    .collect()
            })
            .unwrap_or_default();
        egui::SidePanel::left("sidebar")
            .exact_width(SIDEBAR_W)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ctx, |ui| {
                let full = ui.max_rect();
                ui.painter().vline(
                    full.right() + 9.5,
                    full.y_range().expand(12.0),
                    egui::Stroke::new(1.0, t.line),
                );
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 4.0, t.accent);
                    ui.label(RichText::new("AIDP Desk").font(theme::bold(14.0)));
                });
                ui.add_space(10.0);
                if palette_field(ui).clicked() {
                    self.palette.reset();
                    self.palette_open = true;
                    self.run = None;
                }
                ui.add_space(8.0);
                let section = cx.nav.route.section();
                for item in NAV_ITEMS.iter().filter(|i| i.route != Route::Settings) {
                    let badge =
                        (item.route == Route::Inbox && inbox > 0).then(|| inbox.to_string());
                    let hint = item.key.map_or(String::new(), |k| format!("g {k}"));
                    if nav_row(
                        ui,
                        icon_of(&item.route),
                        item.label,
                        section == item.route,
                        badge,
                    )
                    .on_hover_text(hint)
                    .clicked()
                    {
                        cx.go(item.route.clone());
                    }
                }
                if !running.is_empty() {
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui::section_label(ui, "En cours");
                    });
                    ui.add_space(2.0);
                    for (key, summary) in &running {
                        if run_row(ui, key, summary).clicked() {
                            cx.open_issue(key);
                        }
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if logout_row(ui) {
                        cx.logout();
                    }
                    if let Some(item) = NAV_ITEMS.iter().find(|i| i.route == Route::Settings) {
                        let hint = item.key.map_or(String::new(), |k| format!("g {k}"));
                        if nav_row(
                            ui,
                            icon_of(&item.route),
                            item.label,
                            section == item.route,
                            None,
                        )
                        .on_hover_text(hint)
                        .clicked()
                        {
                            cx.go(item.route.clone());
                        }
                    }
                });
            });
    }

    pub fn topbar(&mut self, ctx: &Context, cx: &mut Cx) {
        let t = theme::get();
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
        egui::TopBottomPanel::top("topbar")
            .exact_height(theme::TOPBAR_H)
            .frame(
                egui::Frame::new()
                    .fill(t.canvas)
                    .inner_margin(egui::Margin::symmetric(theme::PAGE_MARGIN, 0)),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().hline(
                    r.x_range().expand(theme::PAGE_MARGIN as f32),
                    r.bottom(),
                    egui::Stroke::new(1.0, t.line),
                );
                ui.horizontal_centered(|ui| {
                    if cx.nav.can_back() && ui::ghost_button(ui, "\u{2039}").clicked() {
                        cx.back();
                    }
                    if let Route::Issue(k) = cx.nav.route.clone() {
                        if ui::ghost_button(ui, RichText::new("Board").color(t.ink_muted)).clicked()
                        {
                            if cx.nav.can_back() {
                                cx.back();
                            } else {
                                cx.go(Route::Board);
                            }
                        }
                        ui.label(RichText::new("\u{203a}").color(t.ink_faint));
                        let (base, pr_only) = crate::nav::split_pr(&k);
                        let label = if pr_only {
                            format!("{base} · PR")
                        } else {
                            base.to_string()
                        };
                        ui.label(RichText::new(label).font(theme::bold(14.0)));
                    } else {
                        ui.label(RichText::new(cx.nav.route.title()).font(theme::bold(14.0)));
                    }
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
                        if ui::primary_button(ui, "+ Nouveau run")
                            .on_hover_text("Nouveau run (palette : Ctrl+K)")
                            .clicked()
                        {
                            cx.open_run_dialog();
                        }
                        use crate::panes::{Dir, PaneCmd};
                        if self.panes > 1
                            && ui::ghost_button(ui, "\u{2715}")
                                .on_hover_text("Fermer le volet (Ctrl+Maj+W)")
                                .clicked()
                        {
                            cx.pane(PaneCmd::Close);
                        }
                        if ui::ghost_button(ui, "\u{2b13}")
                            .on_hover_text("Scinder vers le bas (Ctrl+Maj+\\)")
                            .clicked()
                        {
                            cx.pane(PaneCmd::Split(Dir::Down));
                        }
                        if ui::ghost_button(ui, "\u{2b12}")
                            .on_hover_text("Scinder à droite (Ctrl+\\)")
                            .clicked()
                        {
                            cx.pane(PaneCmd::Split(Dir::Right));
                        }
                    });
                });
            });
    }

    pub fn statusbar(&mut self, ctx: &Context, cx: &mut Cx) {
        let t = theme::get();
        let dispatcher = cx
            .get::<DispatcherState>(keys::DISPATCHER, "/dispatcher")
            .data;
        let budget = cx.get::<DispatcherBudget>(keys::DISPATCHER_BUDGET, "/dispatcher/budget");
        let needs_history = budget.data.as_deref().is_some_and(|b| b.live.is_none());
        let history = needs_history.then(|| {
            cx.get::<List<RateLimitSnapshot>>("usage/rate-limit-last", "/usage/rate-limit?limit=1")
        });
        let inputs = gauge::gauge_inputs(
            budget.data.as_deref(),
            history
                .as_ref()
                .and_then(|h| h.data.as_deref())
                .and_then(|l| l.0.first()),
        );
        let now = crate::format::now_ms();
        let (text, tone, why) = match cx.phase() {
            Phase::Open => ("Daemon connecté", Tone::Ok, "Flux d'événements ouvert."),
            Phase::Connecting => ("Connexion…", Tone::Muted, "Ouverture du flux d'événements."),
            Phase::Reconnecting => (
                "Reconnexion…",
                Tone::Warn,
                "Flux interrompu : nouvelle tentative automatique (1 à 30 s).",
            ),
            Phase::Unreachable => (
                "Daemon injoignable",
                Tone::Danger,
                "Le daemon ne répond pas.",
            ),
        };
        let url = cx.client.base().to_string();
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(theme::STATUSBAR_H)
            .frame(
                egui::Frame::new()
                    .fill(t.panel)
                    .inner_margin(egui::Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().hline(
                    r.x_range().expand(14.0),
                    r.top(),
                    egui::Stroke::new(1.0, t.line),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui::dot(ui, tone);
                    ui.label(RichText::new(text).small().color(t.ink_muted))
                        .on_hover_text(format!("{why}\n{url}"));
                    if let Some(d) = dispatcher {
                        ui.add_space(10.0);
                        let (text, tone) = match (d.paused, d.mode.as_str()) {
                            (true, _) | (_, "paused") => ("Dispatcher en pause", Tone::Danger),
                            (_, "waiting") => ("Dispatcher en attente", Tone::Warn),
                            _ => ("Dispatcher actif", Tone::Ok),
                        };
                        let mut tip = format!("Slots : {} / {}", d.slots.used, d.slots.max);
                        if !d.last_reason.is_empty() {
                            tip.push_str(&format!("\n{}", d.last_reason));
                        }
                        if let Some(w) = &d.wait_until {
                            tip.push_str(&format!("\nAttente jusqu'à {w}"));
                        }
                        ui::dot(ui, tone);
                        ui.label(RichText::new(text).small().color(t.ink_muted))
                            .on_hover_text(tip);
                    }
                    ui.add_space((ui.available_width() - 2.0 * gauge::MINI_W - 24.0).max(8.0));
                    let [(first, a), (second, b)] = gauge::tightest_first(&inputs);
                    gauge::gauge_mini(ui, first, &a, inputs.source, now);
                    ui.add_space(8.0);
                    gauge::gauge_mini(ui, second, &b, inputs.source, now);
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
