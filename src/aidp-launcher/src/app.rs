use crate::branch::Branch;
use crate::builder::{self, Targets};
use crate::config::{Config, Theme};
use crate::exit_plan::{self, Decision, Phase};
use crate::git;
use crate::git_info::GitInfo;
use crate::jobs::{log, step, Msg, Tx};
use crate::kind::Kind;
use crate::log_line::LogLine;
use crate::logtail::Tail;
use crate::logview;
use crate::services::{self, Services};
use crate::sync::lock;
use crate::tail_gate::Gate;
use crate::theme::{self, Palette};
use eframe::egui;
use egui::{Button, Margin, RichText, Stroke};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MAX_LOG: usize = 5000;
const SIDE_WIDTH: f32 = 332.0;

/// One tailed service log file.
struct Tailed {
    kind: Kind,
    tag: String,
    tail: Tail,
}

/// Tails of the stdout / stderr files of every service, starting at their current end.
fn build_tails(cfg: &Config) -> Vec<Tailed> {
    Kind::ALL
        .into_iter()
        .flat_map(|kind| {
            services::log_files(kind, cfg)
                .into_iter()
                .map(move |(path, tag)| Tailed {
                    kind,
                    tag,
                    tail: Tail::at_end(&path),
                })
        })
        .collect()
}

/// Launcher application state.
pub struct App {
    cfg: Arc<Mutex<Config>>,
    draft: Config,
    draft_args: String,
    services: Arc<Services>,
    tx: Tx,
    rx: Receiver<Msg>,
    status: [bool; Kind::COUNT],
    git: GitInfo,
    branches: Vec<Branch>,
    selected: String,
    busy: Option<String>,
    svc_busy: [bool; Kind::COUNT],
    lines: Vec<LogLine>,
    stop_on_exit: bool,
    show_settings: bool,
    tails: Vec<Tailed>,
    gate: Gate,
    exit_phase: Phase,
    /// Close the window as soon as the stop sequence is done.
    close_when_done: bool,
    theme: Theme,
    /// Native title bar colours applied for this theme (retried until the window exists).
    titlebar_done: bool,
    filter: String,
    auto_scroll: bool,
    logo: egui::TextureHandle,
}

impl App {
    /// Builds the app, starts the status poller and autostarts services.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (cfg, config_error) = match Config::load() {
            Ok(cfg) => (cfg, None),
            Err(error) => (Config::default(), Some(error)),
        };
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, cfg.theme);
        let logo = cc.egui_ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [64, 64],
                include_bytes!("../../assets/logo/aidp-64.rgba"),
            ),
            egui::TextureOptions::LINEAR,
        );
        let (tx, rx) = channel();
        let tx = Tx::new(tx);
        tx.set_ctx(cc.egui_ctx.clone());
        if let Some(error) = config_error {
            log(
                &tx,
                format!("[launcher] {error} ; fichier conservé, réglages par défaut utilisés"),
            );
        }
        let services = Arc::new(Services::default());
        let shared = Arc::new(Mutex::new(cfg.clone()));
        let mut app = App {
            draft_args: crate::spec::join_args(&cfg.desk_args),
            tails: build_tails(&cfg),
            gate: Gate::default(),
            exit_phase: Phase::Idle,
            close_when_done: false,
            draft: cfg.clone(),
            cfg: shared,
            services,
            tx,
            rx,
            status: [false; Kind::COUNT],
            git: GitInfo::default(),
            branches: Vec::new(),
            selected: String::new(),
            busy: None,
            svc_busy: [false; Kind::COUNT],
            lines: Vec::new(),
            stop_on_exit: false,
            show_settings: false,
            theme: cfg.theme,
            titlebar_done: false,
            filter: String::new(),
            auto_scroll: true,
            logo,
        };
        app.services.attach_all(&cfg, &app.tx);
        app.status = app.services.all_status();
        app.refresh_git();
        crate::update_watch::spawn(app.cfg.clone(), app.services.clone(), app.tx.clone());
        crate::auto_update::spawn(&cfg, app.tx.clone());
        let a = cfg.autostart.clone();
        app.job("Autostart", move |c, s, tx| {
            let mut first = true;
            for (k, on) in [
                (Kind::Daemon, a.daemon),
                (Kind::Web, a.web),
                (Kind::Desk, a.desk),
            ] {
                if on {
                    // One-shot pause between two starts (none before the first), on the
                    // job's worker thread: it only runs at launch.
                    if !first {
                        thread::sleep(Duration::from_millis(1500));
                    }
                    first = false;
                    step(tx, format!("Démarrage de {}", k.label()));
                    s.start(k, c, tx);
                }
            }
        });
        app
    }

    fn config(&self) -> Config {
        lock(&self.cfg).clone()
    }

    fn job<F>(&mut self, name: &str, f: F)
    where
        F: FnOnce(&Config, &Services, &Tx) + Send + 'static,
    {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(name.to_string());
        let (cfg, svc, tx) = (self.config(), self.services.clone(), self.tx.clone());
        thread::spawn(move || {
            f(&cfg, &svc, &tx);
            let _ = tx.send(Msg::Done);
        });
    }

    /// Runs a service action in its own thread, independent of the global job lock.
    fn service_action<F>(&mut self, k: Kind, f: F)
    where
        F: FnOnce(&Config, &Services, &Tx) + Send + 'static,
    {
        if self.svc_busy[k.idx()] {
            return;
        }
        self.svc_busy[k.idx()] = true;
        let (cfg, svc, tx) = (self.config(), self.services.clone(), self.tx.clone());
        thread::spawn(move || {
            f(&cfg, &svc, &tx);
            let _ = tx.send(Msg::ServiceDone(k));
        });
    }

    fn refresh_git(&self) {
        let (root, tx) = (self.config().repo_root, self.tx.clone());
        thread::spawn(move || {
            let _ = tx.send(Msg::Git(git::info(&root)));
            let _ = tx.send(Msg::Branches(git::branches(&root)));
        });
    }

    fn push_line(&mut self, l: String) {
        self.lines.push(LogLine::new(l));
        if self.lines.len() > MAX_LOG {
            self.lines.drain(..MAX_LOG / 5);
        }
    }

    /// Reads what the services concerned by an operation appended to their log files, as
    /// decided by the gate. Idle: no read, no wake-up. Offsets are kept between reads.
    /// Returns when to come back, if ever.
    fn poll_tails(&mut self) -> Option<Duration> {
        let mut due = [false; Kind::COUNT];
        let wake = self.gate.tick(Instant::now(), &mut |k| due[k] = true);
        let mut new = Vec::new();
        for t in self.tails.iter_mut().filter(|t| due[t.kind.idx()]) {
            for line in t.tail.poll() {
                new.push(format!("{} {line}", t.tag));
            }
        }
        for k in self.gate.take_forced() {
            new.push(format!(
                "[{}] opération toujours ouverte après {} s : lecture des logs arrêtée (borne de sécurité)",
                Kind::ALL[k].label(),
                crate::tail_gate::MAX_OP.as_secs()
            ));
        }
        for l in new {
            self.push_line(l);
        }
        wake
    }

    /// Handles a close request: with "stop services on exit" the close is cancelled, the
    /// running services are stopped in parallel on a worker, and the window closes after.
    fn on_close_requested(&mut self, ctx: &egui::Context) {
        match exit_plan::on_close_request(self.exit_phase, self.stop_on_exit, self.status) {
            Decision::Close => {}
            Decision::Wait => ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose),
            Decision::BeginStop(kinds) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.exit_phase = Phase::Stopping;
                self.close_when_done = true;
                let (cfg, svc, tx) = (self.config(), self.services.clone(), self.tx.clone());
                thread::spawn(move || {
                    svc.stop_many(&kinds, &cfg, &tx);
                    let _ = tx.send(Msg::ExitReady);
                });
            }
        }
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(l) => self.push_line(l),
                Msg::TailTo(kind, paths) => {
                    // Tails of a service are its stdout then its stderr, as `Spec::log_paths`.
                    let mine = self.tails.iter_mut().filter(|t| t.kind == kind);
                    for (t, p) in mine.zip(&paths) {
                        t.tail.retarget(p);
                    }
                }
                Msg::OpBegin(k, id) => self.gate.begin(k.idx(), id, Instant::now()),
                Msg::OpEnd(k, id) => self.gate.end(k.idx(), id),
                Msg::SelfExit(k) => self.gate.self_exit(k.idx()),
                Msg::ExitReady => self.exit_phase = Phase::Done,
                Msg::Step(s) => self.busy = Some(s),
                Msg::Done => {
                    self.busy = None;
                    self.refresh_git();
                }
                Msg::ServiceDone(k) => self.svc_busy[k.idx()] = false,
                Msg::Status(s) => self.status = s,
                Msg::Git(g) => self.git = g,
                Msg::Branches(b) => {
                    if self.selected.is_empty() || !b.iter().any(|x| x.name == self.selected) {
                        self.selected = self.git.branch.clone();
                    }
                    self.branches = b;
                }
            }
        }
    }

    /// Switches theme, persists it (only the theme: unsaved settings drafts stay untouched).
    fn set_theme(&mut self, ctx: &egui::Context, t: Theme) {
        self.theme = t;
        self.draft.theme = t;
        let mut c = lock(&self.cfg);
        c.theme = t;
        if let Err(e) = c.save() {
            log(&self.tx, format!("[launcher] thème non enregistré : {e}"));
        }
        drop(c);
        theme::apply(ctx, t);
        self.titlebar_done = false;
    }

    fn top_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let r = egui::TopBottomPanel::top("top")
            .frame(panel_frame(p, Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.image((self.logo.id(), egui::vec2(22.0, 22.0)));
                    ui.label(
                        RichText::new("AIDP")
                            .family(theme::pixel())
                            .size(16.0)
                            .color(p.ink),
                    );
                    ui.label(RichText::new("Launcher").color(p.ink_muted));
                    let up = self.status.iter().filter(|s| **s).count();
                    ui.label(
                        RichText::new(format!("{up}/{} actifs", self.status.len()))
                            .size(12.0)
                            .color(p.ink_muted),
                    );
                    if self.exit_phase == Phase::Stopping {
                        ui.spinner();
                        ui.label("arrêt en cours…");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(Button::new("Paramètres")).clicked() {
                            self.show_settings = !self.show_settings;
                        }
                        let (label, next) = match self.theme {
                            Theme::Dark => ("Clair", Theme::Light),
                            Theme::Light => ("Sombre", Theme::Dark),
                        };
                        if ui.add(Button::new(label)).clicked() {
                            self.set_theme(ui.ctx(), next);
                        }
                    });
                });
            });
        edge(ctx, r.response.layer_id, r.response.rect, Edge::Bottom, p);
    }

    fn bottom_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let r = egui::TopBottomPanel::bottom("bottom")
            .frame(panel_frame(p, Margin::symmetric(12, 8)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.stop_on_exit,
                        "Arrêter les services à la fermeture",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Quitter").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            });
        edge(ctx, r.response.layer_id, r.response.rect, Edge::Top, p);
    }

    fn side_panel(&mut self, ctx: &egui::Context, p: Palette) {
        let r = egui::SidePanel::left("side")
            .exact_width(SIDE_WIDTH)
            .resizable(false)
            .frame(panel_frame(p, Margin::same(12)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        card(ui, p, |ui| self.services_ui(ui, p));
                        card(ui, p, |ui| self.git_ui(ui, p));
                        card(ui, p, |ui| self.build_ui(ui, p));
                    });
            });
        edge(ctx, r.response.layer_id, r.response.rect, Edge::Right, p);
    }

    fn services_ui(&mut self, ui: &mut egui::Ui, p: Palette) {
        let idle = self.busy.is_none();
        ui.horizontal(|ui| {
            title(ui, "Services", p);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(idle, |ui| {
                    if compact(ui, "Tout arrêter").clicked() {
                        self.job("Tout arrêter", |c, s, tx| {
                            for k in Kind::ALL.iter().rev() {
                                s.stop(*k, c, tx);
                            }
                        });
                    }
                    if primary(ui, p, "Tout démarrer").clicked() {
                        self.job("Tout démarrer", |c, s, tx| {
                            for k in Kind::ALL {
                                s.start(k, c, tx);
                            }
                        });
                    }
                });
            });
        });
        for k in Kind::ALL {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let up = self.status[k.idx()];
                dot(ui, if up { p.accent } else { p.ink_muted });
                ui.add_sized(
                    [52.0, 18.0],
                    egui::Label::new(RichText::new(k.label()).color(p.ink)).truncate(),
                );
                let free = idle && !self.svc_busy[k.idx()];
                ui.add_enabled_ui(free, |ui| {
                    if ui.add_enabled(!up, compact_btn("Démarrer")).clicked() {
                        self.service_action(k, move |c, s, tx| s.start(k, c, tx));
                    }
                    if ui.add_enabled(up, compact_btn("Arrêter")).clicked() {
                        self.service_action(k, move |c, s, tx| s.stop(k, c, tx));
                    }
                    if compact(ui, "Relancer").clicked() {
                        self.service_action(k, move |c, s, tx| s.restart(k, c, tx));
                    }
                });
                if self.svc_busy[k.idx()] {
                    ui.spinner();
                }
            });
        }
    }

    fn git_ui(&mut self, ui: &mut egui::Ui, p: Palette) {
        let idle = self.busy.is_none();
        title(ui, "Git", p);
        if let Some(e) = &self.git.error {
            ui.colored_label(p.err, e);
        } else {
            ui.label(
                RichText::new(format!(
                    "{} @ {}  {}  avance {} / retard {}",
                    self.git.branch,
                    self.git.head,
                    if self.git.dirty {
                        "[modifié]"
                    } else {
                        "[propre]"
                    },
                    self.git.ahead,
                    self.git.behind
                ))
                .size(12.0)
                .color(p.ink_soft),
            );
        }
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("branches")
                .width(150.0)
                .selected_text(self.selected.clone())
                .show_ui(ui, |ui| {
                    for b in &self.branches {
                        let label = if b.local {
                            b.name.clone()
                        } else {
                            format!("{} (distante)", b.name)
                        };
                        ui.selectable_value(&mut self.selected, b.name.clone(), label);
                    }
                });
            ui.add_enabled_ui(idle, |ui| {
                if compact(ui, "Changer").clicked() {
                    if let Some(b) = self
                        .branches
                        .iter()
                        .find(|b| b.name == self.selected)
                        .cloned()
                    {
                        self.job("Changement de branche", move |c, s, tx| {
                            switch_job(c, s, tx, &b)
                        });
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(idle, |ui| {
                if compact(ui, "Fetch").clicked() {
                    self.job("Fetch", |c, _, tx| {
                        step(tx, "git fetch");
                        git::fetch(&c.repo_root, tx);
                    });
                }
                if compact(ui, "Mettre à jour").clicked() {
                    self.job("Mise à jour", update_job);
                }
            });
        });
    }

    fn build_ui(&mut self, ui: &mut egui::Ui, p: Palette) {
        ui.horizontal(|ui| {
            title(ui, "Build", p);
            if let Some(b) = &self.busy {
                ui.spinner();
                ui.label(RichText::new(b).size(12.0).color(p.ink_muted));
            }
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.busy.is_none(), |ui| {
                let t = [
                    (
                        "Daemon",
                        Targets {
                            daemon: true,
                            ..Default::default()
                        },
                    ),
                    (
                        "Desk",
                        Targets {
                            desk: true,
                            ..Default::default()
                        },
                    ),
                    (
                        "Web",
                        Targets {
                            web: true,
                            ..Default::default()
                        },
                    ),
                    ("Tout", Targets::all()),
                ];
                for (label, targets) in t {
                    if compact(ui, label).clicked() {
                        let name = format!("Build {}", label.to_lowercase());
                        self.job(&name, move |c, s, tx| builder::rebuild(targets, c, s, tx));
                    }
                }
            });
        });
    }

    fn logs_ui(&mut self, ui: &mut egui::Ui, p: Palette) {
        ui.horizontal_wrapped(|ui| {
            title(ui, "Logs", p);
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filtrer…")
                    .desired_width(150.0),
            );
            if !self.filter.is_empty() && compact(ui, "Effacer").clicked() {
                self.filter.clear();
            }
            ui.checkbox(&mut self.auto_scroll, "Auto-scroll");
            if compact(ui, "Copier").clicked() {
                let needle = self.filter.to_lowercase();
                let text = self
                    .lines
                    .iter()
                    .filter(|l| l.matches(&needle))
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(text);
            }
            if compact(ui, "Vider").clicked() {
                self.lines.clear();
            }
        });
        egui::Frame::new()
            .fill(p.term)
            .stroke(Stroke::new(1.0, p.line))
            .corner_radius(6)
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let row_h = ui.fonts(|f| f.row_height(&font));
                let needle = self.filter.to_lowercase();
                let shown: Vec<&LogLine> =
                    self.lines.iter().filter(|l| l.matches(&needle)).collect();
                egui::ScrollArea::both()
                    .auto_shrink([false; 2])
                    .stick_to_bottom(self.auto_scroll)
                    .show_rows(ui, row_h, shown.len(), |ui, range| {
                        for l in &shown[range] {
                            ui.add(
                                egui::Label::new(logview::layout(&l.text, &font))
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        }
                    });
            });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let d = &mut self.draft;
        egui::Grid::new("settings")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                for (label, val) in [
                    ("Racine du dépôt", &mut d.repo_root),
                    ("Fichier PID du daemon", &mut d.daemon_pid_file),
                    ("Dossier gateway", &mut d.gateway_dir),
                    ("Racine des skills", &mut d.skill_root),
                    ("Vault", &mut d.vault),
                    ("Racine des sources", &mut d.source_root),
                    ("Dossier UI", &mut d.ui_dir),
                    ("Fichier du jeton UI", &mut d.ui_token_file),
                    ("Dossier des binaires", &mut d.bin_dir),
                    ("URL du daemon", &mut d.daemon_url),
                    ("Commande web", &mut d.web_cmd),
                    ("URL web", &mut d.web_url),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(val).desired_width(380.0));
                    ui.end_row();
                }
                ui.label("Arguments de desk");
                ui.add(egui::TextEdit::singleline(&mut self.draft_args).desired_width(380.0));
                ui.end_row();
                ui.label("Démarrage auto");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut d.autostart.daemon, "daemon");
                    ui.checkbox(&mut d.autostart.web, "web");
                    ui.checkbox(&mut d.autostart.desk, "desk");
                });
                ui.end_row();
            });
        ui.checkbox(
            &mut d.lan_access,
            "Accès réseau local (bind 0.0.0.0 + jeton UI)",
        );
        ui.checkbox(
            &mut d.auto_update_on_start,
            "Mettre à jour automatiquement au démarrage",
        );
        if ui.button("Enregistrer").clicked() {
            self.draft.desk_args = crate::spec::split_args(&self.draft_args);
            self.draft.theme = self.theme;
            match self.draft.save() {
                Ok(()) => log(&self.tx, "[launcher] réglages enregistrés"),
                Err(e) => log(
                    &self.tx,
                    format!("[launcher] échec de l'enregistrement : {e}"),
                ),
            }
            *lock(&self.cfg) = self.draft.clone();
            self.tails = build_tails(&self.draft);
            self.refresh_git();
        }
    }
}

#[derive(Clone, Copy)]
enum Edge {
    Top,
    Bottom,
    Right,
}

/// 1 px `line` border on one side of a panel.
fn edge(ctx: &egui::Context, layer: egui::LayerId, r: egui::Rect, side: Edge, p: Palette) {
    let (a, b) = match side {
        Edge::Top => (r.left_top(), r.right_top()),
        Edge::Bottom => (r.left_bottom(), r.right_bottom()),
        Edge::Right => (r.right_top(), r.right_bottom()),
    };
    let off = match side {
        Edge::Top => egui::vec2(0.0, 0.5),
        Edge::Bottom => egui::vec2(0.0, -0.5),
        Edge::Right => egui::vec2(-0.5, 0.0),
    };
    ctx.layer_painter(layer)
        .line_segment([a + off, b + off], Stroke::new(1.0, p.line));
}

fn panel_frame(p: Palette, margin: Margin) -> egui::Frame {
    egui::Frame::new().fill(p.panel).inner_margin(margin)
}

/// Dense bordered card: card fill, 1 px line, 6 px radius, 12 px padding.
fn card(ui: &mut egui::Ui, p: Palette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(6)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(4.0);
}

fn title(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.label(
        RichText::new(text)
            .family(theme::serif())
            .size(15.0)
            .color(p.ink),
    );
}

fn compact_btn(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).size(12.0)).min_size(egui::vec2(0.0, 22.0))
}

fn compact(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(compact_btn(text))
}

fn primary(ui: &mut egui::Ui, p: Palette, text: &str) -> egui::Response {
    ui.add(
        Button::new(RichText::new(text).size(12.0).color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(0.0, 22.0)),
    )
}

/// 8 px status dot.
fn dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 4.0, color);
}

fn update_job(c: &Config, s: &Services, tx: &Tx) {
    let root = &c.repo_root;
    if git::info(root).dirty {
        log(tx, "[git] arbre de travail modifié : mise à jour refusée");
        return;
    }
    let old = git::head(root);
    step(tx, "git pull --ff-only");
    if !git::pull(root, tx) {
        return;
    }
    after_move(c, s, tx, &old);
}

fn switch_job(c: &Config, s: &Services, tx: &Tx, b: &Branch) {
    let root = &c.repo_root;
    if git::info(root).dirty {
        log(tx, "[git] arbre de travail modifié : changement refusé");
        return;
    }
    let old = git::head(root);
    step(tx, format!("git checkout {}", b.name));
    if !git::checkout(root, b, tx) {
        return;
    }
    after_move(c, s, tx, &old);
}

fn after_move(c: &Config, s: &Services, tx: &Tx, old: &str) {
    let new = git::head(&c.repo_root);
    if old == new || old.is_empty() {
        log(tx, "[git] HEAD inchangé");
        return;
    }
    let paths = git::changed(&c.repo_root, old, &new);
    log(tx, format!("[git] {} fichier(s) modifié(s)", paths.len()));
    let t = Targets::from_paths(&paths);
    if t.is_empty() {
        log(tx, "[git] rien à reconstruire");
    } else {
        builder::rebuild(t, c, s, tx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.on_close_requested(ctx);
        }
        if self.close_when_done && self.exit_phase == Phase::Done {
            self.close_when_done = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !self.titlebar_done {
            self.titlebar_done = theme::set_titlebar(self.theme);
        }
        // Tail the service logs only during an operation (and its settle window), and only
        // while the window is visible; the gate says when to come back, idle = never.
        if !ctx.input(|i| i.viewport().minimized).unwrap_or(false) {
            if let Some(d) = self.poll_tails() {
                ctx.request_repaint_after(d);
            }
        }
        let p = self.theme.palette();
        self.top_bar(ctx, p);
        self.bottom_bar(ctx, p);
        self.side_panel(ctx, p);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| self.logs_ui(ui, p));
        let mut open = self.show_settings;
        egui::Window::new("Paramètres")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| self.settings_ui(ui));
        self.show_settings = open;
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Normally the close sequence already stopped everything (see `on_close_requested`);
        // this is the fallback when the window is destroyed without a close request.
        if self.stop_on_exit && self.exit_phase == Phase::Idle {
            let cfg = self.config();
            self.services.stop_many(&Kind::ALL, &cfg, &self.tx);
        }
    }
}
