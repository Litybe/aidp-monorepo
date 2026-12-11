//! App chrome: sidebar, top bar, login and unreachable screens, global shortcuts.
use crate::api::{
    keys,
    types::{
        DispatcherBudget, DispatcherState, InboxEntry, List, Project, ProviderQuotas,
        RateLimitSnapshot,
    },
};
use crate::cx::{Cx, Request};
use crate::nav::{Nav, Route, SessionRequest, NAV_ITEMS};
use crate::pages::sessions::{MetaAct, SideGroup, SideRow, STATUSES};
use crate::palette::Palette;
use crate::realtime::Phase;
use crate::run_dialog::RunDialog;
use crate::shortcuts::{resolve_key, resolve_mouse, Chord, Hist, Shortcut};
use crate::theme::{self, SIDEBAR_W};
use crate::ui::{self, gauge, Tone};
use egui::{Context, Response, RichText, Ui};

fn icon_of(r: &crate::nav::Route) -> &'static str {
    use crate::nav::Route;
    use egui_phosphor::regular as i;
    match r {
        Route::Home => i::HOUSE,
        Route::Board => i::KANBAN,
        Route::Agents => i::ROBOT,
        Route::Sessions => i::CHATS,
        Route::Inbox => i::TRAY,
        Route::Unity => i::CUBE,
        Route::Budget => i::CHART_BAR,
        Route::Memory => i::DATABASE,
        Route::Art => i::IMAGE,
        Route::Settings => i::SLIDERS_HORIZONTAL,
        Route::Issue(_) => "",
    }
}

/// Short sidebar menu, in order; labels and chords come from `NAV_ITEMS`. The other pages sit under « Configuration ».
const MENU: [Route; 4] = [Route::Home, Route::Board, Route::Inbox, Route::Settings];

/// Session list groups: label, and whether the group starts open.
/// `None` = the pinned sessions, whatever their status.
const SESSION_GROUPS: [(Option<SideGroup>, &str, bool); 4] = [
    (None, "Épinglées", true),
    (Some(SideGroup::Reply), "À répondre", true),
    (Some(SideGroup::Running), "En cours", true),
    (Some(SideGroup::Done), "Terminées", false),
];

fn row_frame(ui: &mut Ui, h: f32, selected: bool) -> (egui::Rect, Response) {
    let t = theme::get();
    let (rect, r) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let fill = if selected {
        t.selected
    } else if r.hovered() {
        theme::HOVER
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
    let color = if selected { t.ink } else { t.ink_soft };
    let p = ui.painter();
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 18.0, cy),
        egui::Align2::CENTER_CENTER,
        icon,
        theme::icon(16.0),
        if selected { t.accent } else { t.ink_muted },
    );
    p.text(
        egui::pos2(rect.left() + 36.0, cy),
        egui::Align2::LEFT_CENTER,
        label,
        theme::medium(theme::SIZE_BODY),
        color,
    );
    if let Some(b) = badge {
        let g = p.layout_no_wrap(
            b,
            egui::FontId::proportional(theme::SIZE_SMALL),
            t.on_accent,
        );
        let pill = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 19.0, cy),
            egui::vec2((g.size().x + 10.0).max(18.0), 18.0),
        );
        p.rect_filled(pill, 9.0, t.accent);
        p.galley(pill.center() - g.size() / 2.0, g, t.on_accent);
    }
    r
}

/// One session of the list: status dot, title, provider (or `shell`) on the right.
fn session_row(ui: &mut Ui, row: &SideRow, selected: bool) -> Response {
    let t = theme::get();
    let (rect, r) = row_frame(ui, 28.0, selected);
    let p = ui.painter();
    let cy = rect.center().y;
    let dot = match row.group {
        SideGroup::Reply => t.accent,
        SideGroup::Running => t.running,
        SideGroup::Done => t.ink_faint,
    };
    p.circle_filled(egui::pos2(rect.left() + 16.0, cy), 3.5, dot);
    let meta = p.layout_no_wrap(
        row.meta.clone(),
        egui::FontId::proportional(theme::SIZE_SMALL),
        t.ink_muted,
    );
    let mw = meta.size().x;
    p.galley(
        egui::pos2(rect.right() - 10.0 - mw, cy - meta.size().y / 2.0),
        meta,
        t.ink_muted,
    );
    let color = if selected { t.ink } else { t.ink_soft };
    let room = (rect.width() - 28.0 - mw - 20.0).max(0.0);
    let mut job = egui::text::LayoutJob::simple_singleline(
        row.title.clone(),
        egui::FontId::proportional(theme::SIZE_BODY),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    p.galley(
        egui::pos2(rect.left() + 28.0, cy - g.size().y / 2.0),
        g,
        color,
    );
    r.on_hover_text(&row.title)
}

fn logout_row(ui: &mut Ui) -> bool {
    let t = theme::get();
    let (rect, r) = row_frame(ui, theme::NAV_ROW_H, false);
    let p = ui.painter();
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 18.0, cy),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::SIGN_OUT,
        theme::icon(16.0),
        t.ink_muted,
    );
    p.text(
        egui::pos2(rect.left() + 36.0, cy),
        egui::Align2::LEFT_CENTER,
        "Déconnexion",
        theme::medium(theme::SIZE_BODY),
        if r.hovered() { t.failure } else { t.ink_soft },
    );
    r.clicked()
}

fn palette_field(ui: &mut Ui) -> Response {
    let t = theme::get();
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::INPUT_H),
        egui::Sense::click(),
    );
    let p = ui.painter();
    p.rect(
        rect,
        theme::RADIUS_INPUT,
        t.canvas,
        egui::Stroke::new(1.0, if r.hovered() { t.line_strong } else { t.line }),
        egui::StrokeKind::Inside,
    );
    let cy = rect.center().y;
    p.text(
        egui::pos2(rect.left() + 17.0, cy),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::regular::MAGNIFYING_GLASS,
        theme::icon(14.0),
        t.ink_faint,
    );
    p.text(
        egui::pos2(rect.left() + 32.0, cy),
        egui::Align2::LEFT_CENTER,
        "Rechercher…",
        egui::FontId::proportional(theme::SIZE_BODY),
        t.ink_faint,
    );
    let chip = p.layout_no_wrap(
        "Ctrl K".into(),
        egui::FontId::monospace(theme::SIZE_LABEL),
        t.ink_soft,
    );
    let chip_r = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 10.0 - (chip.size().x + 10.0) / 2.0, cy),
        chip.size() + egui::vec2(10.0, 2.0),
    );
    p.rect_filled(chip_r, 4.0, t.raised);
    p.galley(chip_r.center() - chip.size() / 2.0, chip, t.ink_soft);
    r.on_hover_text("Palette de commandes (Ctrl+K)")
}

/// Ctrl+\ split right, Ctrl+Shift+\ split down, Ctrl+Shift+W close, Ctrl+Shift+M maximize/restore, Ctrl+Shift+T new tab,
/// Ctrl+PageDown / Ctrl+PageUp next / previous tab, Ctrl+Alt+arrows move the focus.
pub fn pane_shortcut(key: egui::Key, m: &egui::Modifiers) -> Option<crate::panes::PaneCmd> {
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
    pub text_menu: crate::text_menu::TextMenu,
    /// Ctrl+K, `/` or `?` pressed.
    pub palette_open: bool,
    palette: Palette,
    run: Option<RunDialog>,
    run_seq: u64,
    login_token: String,
    login_remember: bool,
    /// Number of panes (the close button only shows with 2 or more).
    pub panes: usize,
    /// A right split would stack (focused pane too narrow): the tooltip says so.
    pub split_stacks: bool,
    /// Pane commands raised by shortcuts this frame.
    pub pane_cmds: Vec<crate::panes::PaneCmd>,
    /// Sidebar visibility (user toggle, persisted in `cx.prefs()`); `None` = not read yet.
    sidebar: Option<bool>,
    /// Session groups toggled from their default (open, open, closed).
    flipped: [bool; 4],
    /// Inline rename in the session list: (session id, text).
    rename: Option<(String, String)>,
}

const PREF_SIDEBAR: &str = "shell/sidebar";

impl Shell {
    /// Shown by default; the saved choice is read once.
    fn sidebar_shown(&mut self, cx: &mut Cx) -> bool {
        *self
            .sidebar
            .get_or_insert_with(|| cx.prefs().parse::<bool>(PREF_SIDEBAR).unwrap_or(true))
    }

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
        self.text_menu.apply(ctx, nav);
        for e in events {
            let hist = match &e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => resolve_key(*key, *modifiers, typing),
                egui::Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } => resolve_mouse(*button),
                _ => None,
            };
            if let Some(h) = hist {
                match h {
                    Hist::Back => nav.back(),
                    Hist::Forward => nav.forward(),
                    Hist::Undo => nav.pending_hist = Some(false),
                    Hist::Redo => nav.pending_hist = Some(true),
                }
                continue;
            }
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

    pub fn sidebar(&mut self, ctx: &Context, cx: &mut Cx, rows: &[SideRow]) {
        if !self.sidebar_shown(cx) {
            return;
        }
        let t = theme::get();
        let inbox = cx
            .get::<List<InboxEntry>>(keys::INBOX, "/inbox")
            .data
            .map_or(0, |l| {
                l.0.iter().filter(|e| e.kind != "runningSession").count()
            });
        let projects = cx.get::<List<Project>>(keys::PROJECTS, "/projects").data;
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
                let names = projects.as_deref().map(|l| &l.0[..]).unwrap_or(&[]);
                let shown = cx
                    .project
                    .as_deref()
                    .and_then(|id| names.iter().find(|p| p.id == id))
                    .map_or("Tous les projets", |p| p.name.as_str());
                let (rect, hr) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 40.0),
                    egui::Sense::click(),
                );
                let p = ui.painter();
                if hr.hovered() {
                    p.rect_filled(rect, theme::RADIUS_INPUT, theme::HOVER);
                }
                let cy = rect.center().y;
                // Idle animation: blinking prompt cursor + 2 px hop on hover.
                // Time-based, repaints only at the next blink edge (or while hopping).
                let now = ui.ctx().input(|i| i.time);
                let hop_id = egui::Id::new("aidp_logo_hop");
                let (mut hop_t0, was_hov) = ui
                    .ctx()
                    .data_mut(|d| d.get_temp::<(f64, bool)>(hop_id))
                    .unwrap_or((-1.0, false));
                if hr.hovered() && !was_hov {
                    hop_t0 = now;
                }
                ui.ctx()
                    .data_mut(|d| d.insert_temp(hop_id, (hop_t0, hr.hovered())));
                let hop_u = ((now - hop_t0) / 0.25) as f32;
                let lift = if (0.0..1.0).contains(&hop_u) {
                    ui.ctx().request_repaint();
                    2.0 * (hop_u * std::f32::consts::PI).sin()
                } else {
                    0.0
                };
                let logo = egui::Rect::from_center_size(
                    egui::pos2(rect.left() + 21.0, cy - lift),
                    egui::vec2(26.0, 26.0),
                );
                let id = egui::Id::new("aidp_logo_tex");
                let tex = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id));
                let tex = tex.unwrap_or_else(|| {
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [64, 64],
                        include_bytes!("../../assets/logo/aidp-64.rgba"),
                    );
                    let h = ui
                        .ctx()
                        .load_texture("aidp_logo", img, egui::TextureOptions::NEAREST);
                    ui.ctx().data_mut(|d| d.insert_temp(id, h.clone()));
                    h
                });
                p.image(
                    tex.id(),
                    logo,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                const BLINK: f64 = 0.6;
                let phase = now % (2.0 * BLINK);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(
                        BLINK - phase % BLINK + 0.01,
                    ));
                if phase >= BLINK {
                    // Cursor "_" = texture px x32..44, y28..32; paint screen color over it.
                    let px = |v: f32| v * 26.0 / 64.0;
                    let cur = egui::Rect::from_min_max(
                        logo.min + egui::vec2(px(32.0), px(28.0)),
                        logo.min + egui::vec2(px(44.0), px(32.0)),
                    )
                    .expand(1.0); // covers the scaled-texture edge blend
                    let c = include_bytes!("../../assets/logo/aidp-64.rgba");
                    let o = (18 * 64 + 40) * 4;
                    p.rect_filled(cur, 0.0, egui::Color32::from_rgb(c[o], c[o + 1], c[o + 2]));
                }
                p.text(
                    egui::pos2(rect.left() + 42.0, cy - 8.0),
                    egui::Align2::LEFT_CENTER,
                    "AIDP Desk",
                    theme::bold(13.0),
                    t.ink,
                );
                let mut job = egui::text::LayoutJob::simple_singleline(
                    shown.to_string(),
                    egui::FontId::proportional(theme::SIZE_SMALL),
                    t.ink_muted,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(
                    (rect.width() - 42.0 - 34.0).max(0.0),
                );
                let pg = p.layout_job(job);
                p.galley(
                    egui::pos2(rect.left() + 42.0, cy + 8.0 - pg.size().y / 2.0),
                    pg,
                    t.ink_muted,
                );
                p.text(
                    egui::pos2(rect.right() - 14.0, cy),
                    egui::Align2::CENTER_CENTER,
                    egui_phosphor::regular::CARET_UP_DOWN,
                    theme::icon(14.0),
                    t.ink_muted,
                );
                let pid = ui.make_persistent_id("project");
                if hr.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(pid));
                }
                egui::popup_below_widget(
                    ui,
                    pid,
                    &hr,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(200.0);
                        ui.selectable_value(&mut *cx.project, None, "Tous les projets");
                        for p in names {
                            ui.selectable_value(&mut *cx.project, Some(p.id.clone()), &p.name);
                        }
                    },
                );
                let section = cx.nav.route.section();
                egui::TopBottomPanel::bottom("side_foot")
                    .frame(egui::Frame::new())
                    .show_separator_line(false)
                    .show_inside(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let top = ui.max_rect().top();
                        ui.painter().hline(
                            ui.max_rect().x_range().expand(10.0),
                            top,
                            egui::Stroke::new(1.0, t.line),
                        );
                        ui.add_space(8.0);
                        if logout_row(ui) {
                            cx.logout();
                        }
                    });
                ui.add_space(12.0);
                if palette_field(ui).clicked() {
                    self.palette.reset();
                    self.palette_open = true;
                    self.run = None;
                }
                ui.add_space(8.0);
                if nav_row(
                    ui,
                    egui_phosphor::regular::PLUS,
                    "Nouvelle session",
                    false,
                    None,
                )
                .on_hover_text("Nouvelle session agent")
                .clicked()
                {
                    cx.go(Route::Sessions);
                    cx.nav.pending_session = Some(SessionRequest::New);
                }
                for route in MENU {
                    let Some(item) = NAV_ITEMS.iter().find(|i| i.route == route) else {
                        continue;
                    };
                    let badge = (route == Route::Inbox && inbox > 0).then(|| inbox.to_string());
                    let hint = item.key.map_or(String::new(), |k| format!("g {k}"));
                    if nav_row(ui, icon_of(&route), item.label, section == route, badge)
                        .on_hover_text(hint)
                        .clicked()
                    {
                        cx.go(route);
                    }
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if rows.is_empty() {
                            ui::muted(ui, "Aucune session.");
                        }
                        let here = cx.nav.route == Route::Sessions;
                        for (i, (group, label, open_by_default)) in
                            SESSION_GROUPS.into_iter().enumerate()
                        {
                            let items: Vec<&SideRow> = rows
                                .iter()
                                .filter(|r| {
                                    r.pinned == group.is_none()
                                        && group.is_none_or(|g| r.group == g)
                                })
                                .collect();
                            if items.is_empty() {
                                continue;
                            }
                            let open = open_by_default ^ self.flipped[i];
                            let (rect, hr) = row_frame(ui, 24.0, false);
                            let p = ui.painter();
                            let cy = rect.center().y;
                            p.text(
                                egui::pos2(rect.left() + 12.0, cy),
                                egui::Align2::CENTER_CENTER,
                                if open {
                                    egui_phosphor::regular::CARET_DOWN
                                } else {
                                    egui_phosphor::regular::CARET_RIGHT
                                },
                                theme::icon(11.0),
                                t.ink_muted,
                            );
                            p.text(
                                egui::pos2(rect.left() + 24.0, cy),
                                egui::Align2::LEFT_CENTER,
                                format!("{label} · {}", items.len()),
                                theme::medium(theme::SIZE_SMALL),
                                t.ink_muted,
                            );
                            if hr.clicked() {
                                self.flipped[i] = !self.flipped[i];
                            }
                            if !open {
                                continue;
                            }
                            for row in items {
                                if self
                                    .rename
                                    .as_ref()
                                    .is_some_and(|(r, _)| Some(r) == row.id.as_ref())
                                {
                                    let mut done = None;
                                    if let Some((rid, buf)) = self.rename.as_mut() {
                                        let (rect, _) = row_frame(ui, 28.0, false);
                                        let te = ui.put(
                                            rect.shrink2(egui::vec2(4.0, 2.0)),
                                            egui::TextEdit::singleline(buf),
                                        );
                                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                            done = Some(None);
                                        } else if te.lost_focus() {
                                            done = Some(Some((rid.clone(), buf.clone())));
                                        } else if !te.has_focus() {
                                            te.request_focus();
                                        }
                                    }
                                    if let Some(d) = done {
                                        cx.nav.pending_meta =
                                            d.map(|(id, t)| (id, MetaAct::Rename(t)));
                                        self.rename = None;
                                    }
                                    continue;
                                }
                                let r = session_row(ui, row, here && row.active);
                                if r.clicked() {
                                    cx.go(Route::Sessions);
                                    cx.nav.pending_session = Some(row.open.clone());
                                }
                                let Some(id) = &row.id else { continue };
                                r.context_menu(|ui| {
                                    if ui.button("Copier le titre").clicked() {
                                        ui.ctx().copy_text(row.title.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Copier l'ID").clicked() {
                                        ui.ctx().copy_text(id.clone());
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    for st in STATUSES {
                                        if ui
                                            .selectable_label(row.status == Some(st), st.label())
                                            .clicked()
                                        {
                                            cx.nav.pending_meta =
                                                Some((id.clone(), MetaAct::Status(Some(st))));
                                            ui.close_menu();
                                        }
                                    }
                                    if ui
                                        .selectable_label(row.status.is_none(), "sans statut")
                                        .clicked()
                                    {
                                        cx.nav.pending_meta =
                                            Some((id.clone(), MetaAct::Status(None)));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button("Renommer").clicked() {
                                        self.rename = Some((id.clone(), row.title.clone()));
                                        ui.close_menu();
                                    }
                                    if row.titled && ui.button("Titre d'origine").clicked() {
                                        cx.nav.pending_meta =
                                            Some((id.clone(), MetaAct::Rename(String::new())));
                                        ui.close_menu();
                                    }
                                    let pin = if row.pinned {
                                        "Désépingler"
                                    } else {
                                        "Épingler"
                                    };
                                    if ui.button(pin).clicked() {
                                        cx.nav.pending_meta = Some((id.clone(), MetaAct::Pin));
                                        ui.close_menu();
                                    }
                                });
                            }
                            ui.add_space(6.0);
                        }
                    });
            });
    }

    pub fn topbar(&mut self, ctx: &Context, cx: &mut Cx) {
        let t = theme::get();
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
                    let shown = self.sidebar_shown(cx);
                    if ui::ghost_button(ui, egui_phosphor::regular::SIDEBAR_SIMPLE)
                        .on_hover_text(if shown {
                            "Masquer la barre latérale"
                        } else {
                            "Afficher la barre latérale"
                        })
                        .clicked()
                    {
                        self.sidebar = Some(!shown);
                        cx.prefs().set(PREF_SIDEBAR, &(!shown).to_string());
                    }
                    if cx.nav.can_back()
                        && ui::ghost_button(ui, egui_phosphor::regular::CARET_LEFT).clicked()
                    {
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
                        ui.label(
                            RichText::new(egui_phosphor::regular::CARET_RIGHT).color(t.ink_muted),
                        );
                        let (base, pr_only) = crate::nav::split_pr(&k);
                        let label = if pr_only {
                            format!("{base} · PR")
                        } else {
                            base.to_string()
                        };
                        ui.add(
                            egui::Label::new(RichText::new(&label).font(theme::bold(14.0)))
                                .truncate(),
                        );
                    } else {
                        ui.label(RichText::new(cx.nav.route.title()).font(theme::bold(14.0)));
                    }
                    // "+" seul seulement si la place restante pour le groupe de droite est vraiment courte.
                    let narrow = ui.available_width() < 280.0;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::primary_button(ui, if narrow { "+" } else { "+ Nouveau run" })
                            .on_hover_text("Nouveau run (palette : Ctrl+K)")
                            .clicked()
                        {
                            cx.open_run_dialog();
                        }
                        use crate::panes::{Dir, PaneCmd};
                        if self.panes > 1
                            && ui::ghost_button(ui, egui_phosphor::regular::X)
                                .on_hover_text("Fermer le volet (Ctrl+Maj+W)")
                                .clicked()
                        {
                            cx.pane(PaneCmd::Close);
                        }
                        if ui::ghost_button(ui, egui_phosphor::regular::SQUARE_SPLIT_VERTICAL)
                            .on_hover_text("Scinder vers le bas (Ctrl+Maj+\\)")
                            .clicked()
                        {
                            cx.pane(PaneCmd::Split(Dir::Down));
                        }
                        if ui::ghost_button(ui, egui_phosphor::regular::SQUARE_SPLIT_HORIZONTAL)
                            .on_hover_text(if self.split_stacks {
                                "Scinder en bas (Ctrl+\\)"
                            } else {
                                "Scinder à droite (Ctrl+\\)"
                            })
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
        let quotas = cx
            .store
            .get_with::<ProviderQuotas>("usage/provider-quotas", |c| {
                match c.get::<ProviderQuotas>("/usage/provider-quotas") {
                    Err(e) if e.is_not_found() => Ok(ProviderQuotas::default()),
                    r => r,
                }
            });
        let inputs = gauge::gauge_inputs(
            budget.data.as_deref(),
            history
                .as_ref()
                .and_then(|h| h.data.as_deref())
                .and_then(|l| l.0.first()),
        );
        let now = crate::format::now_ms();
        let provider_minis = quotas
            .data
            .as_deref()
            .map(|q| gauge::summarize_provider_quotas(q, now))
            .unwrap_or_default();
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
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for pm in provider_minis.iter().rev() {
                            gauge::provider_mini(ui, pm);
                            let sep = ui
                                .allocate_exact_size(egui::vec2(1.0, 14.0), egui::Sense::hover())
                                .0;
                            ui.painter().vline(
                                sep.center().x,
                                sep.y_range(),
                                egui::Stroke::new(1.0, t.line),
                            );
                        }
                        let [(first, a), (second, b)] = gauge::tightest_first(&inputs);
                        if ui.available_width() > 360.0 {
                            gauge::gauge_mini(ui, second, &b, inputs.source, now);
                        }
                        gauge::gauge_mini(ui, first, &a, inputs.source, now);
                        ui.label(RichText::new("Claude").small().color(t.ink_muted));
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
                    ui.set_width(340.0_f32.min(ui.available_width()));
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
