use crate::builder::{self, Targets};
use crate::config::Config;
use crate::exit_plan::{self, Decision, Phase};
use crate::git::{self, Branch, GitInfo};
use crate::jobs::{log, step, Msg, Tx};
use crate::logtail::Tail;
use crate::services::{self, Kind, Services};
use crate::tail_gate::Gate;
use eframe::egui;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MAX_LOG: usize = 5000;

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
    status: [bool; 3],
    git: GitInfo,
    branches: Vec<Branch>,
    selected: String,
    busy: Option<String>,
    svc_busy: [bool; 3],
    lines: Vec<String>,
    stop_on_exit: bool,
    show_settings: bool,
    tails: Vec<Tailed>,
    gate: Gate,
    exit_phase: Phase,
    /// Close the window as soon as the stop sequence is done.
    close_when_done: bool,
}

impl App {
    /// Builds the app, starts the status poller and autostarts services.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Config::load();
        let (tx, rx) = channel();
        let tx = Tx::new(tx);
        tx.set_ctx(cc.egui_ctx.clone());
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
            status: [false; 3],
            git: GitInfo::default(),
            branches: Vec::new(),
            selected: String::new(),
            busy: None,
            svc_busy: [false; 3],
            lines: Vec::new(),
            stop_on_exit: false,
            show_settings: false,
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
                    step(tx, format!("Starting {}", k.label()));
                    s.start(k, c, tx);
                }
            }
        });
        app
    }

    fn config(&self) -> Config {
        self.cfg.lock().unwrap_or_else(|e| e.into_inner()).clone()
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
            let _ = tx.send(Msg::ServiceDone(k.idx()));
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
        self.lines.push(l);
        if self.lines.len() > MAX_LOG {
            self.lines.drain(..MAX_LOG / 5);
        }
    }

    /// Reads what the services concerned by an operation appended to their log files, as
    /// decided by the gate. Idle: no read, no wake-up. Offsets are kept between reads.
    /// Returns when to come back, if ever.
    fn poll_tails(&mut self) -> Option<Duration> {
        let mut due = [false; 3];
        let wake = self.gate.tick(Instant::now(), &mut |k| due[k] = true);
        let mut new = Vec::new();
        for t in self.tails.iter_mut().filter(|t| due[t.kind.idx()]) {
            for line in t.tail.poll() {
                new.push(format!("{} {line}", t.tag));
            }
        }
        for k in self.gate.take_forced() {
            new.push(format!(
                "[{}] operation still open after {} s: log reading stopped (safety bound)",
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
                Msg::TailTo(i, paths) => {
                    // Tails of a service are its stdout then its stderr, as `Spec::log_paths`.
                    let mine = self.tails.iter_mut().filter(|t| t.kind.idx() == i);
                    for (t, p) in mine.zip(&paths) {
                        t.tail.retarget(p);
                    }
                }
                Msg::OpBegin(i, id) => self.gate.begin(i, id, Instant::now()),
                Msg::OpEnd(i, id) => self.gate.end(i, id),
                Msg::SelfExit(i) => self.gate.self_exit(i),
                Msg::ExitReady => self.exit_phase = Phase::Done,
                Msg::Step(s) => self.busy = Some(s),
                Msg::Done => {
                    self.busy = None;
                    self.refresh_git();
                }
                Msg::ServiceDone(i) => self.svc_busy[i] = false,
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

    fn services_ui(&mut self, ui: &mut egui::Ui) {
        let idle = self.busy.is_none();
        ui.heading("Services");
        for k in Kind::ALL {
            ui.horizontal(|ui| {
                let up = self.status[k.idx()];
                let (txt, col) = if up {
                    ("running", egui::Color32::from_rgb(60, 180, 75))
                } else {
                    ("stopped", egui::Color32::from_rgb(200, 70, 70))
                };
                ui.label(format!("{:<7}", k.label()));
                ui.colored_label(col, txt);
                let free = idle && !self.svc_busy[k.idx()];
                ui.add_enabled_ui(free, |ui| {
                    if ui.add_enabled(!up, egui::Button::new("Start")).clicked() {
                        self.service_action(k, move |c, s, tx| s.start(k, c, tx));
                    }
                    if ui.add_enabled(up, egui::Button::new("Stop")).clicked() {
                        self.service_action(k, move |c, s, tx| s.stop(k, c, tx));
                    }
                    if ui.button("Restart").clicked() {
                        self.service_action(k, move |c, s, tx| s.restart(k, c, tx));
                    }
                });
                if self.svc_busy[k.idx()] {
                    ui.spinner();
                }
            });
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(idle, |ui| {
                if ui.button("Start all").clicked() {
                    self.job("Start all", |c, s, tx| {
                        for k in Kind::ALL {
                            s.start(k, c, tx);
                        }
                    });
                }
                if ui.button("Stop all").clicked() {
                    self.job("Stop all", |c, s, tx| {
                        for k in Kind::ALL.iter().rev() {
                            s.stop(*k, c, tx);
                        }
                    });
                }
            });
        });
    }

    fn git_ui(&mut self, ui: &mut egui::Ui) {
        let idle = self.busy.is_none();
        ui.heading("Git");
        if let Some(e) = &self.git.error {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        } else {
            ui.label(format!(
                "branch {} @ {}  {}  ahead {} / behind {}",
                self.git.branch,
                self.git.head,
                if self.git.dirty { "[dirty]" } else { "[clean]" },
                self.git.ahead,
                self.git.behind
            ));
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(idle, |ui| {
                if ui.button("Fetch").clicked() {
                    self.job("Fetch", |c, _, tx| {
                        step(tx, "git fetch");
                        git::fetch(&c.repo_root, tx);
                    });
                }
                if ui.button("Update (pull --ff-only)").clicked() {
                    self.job("Update", update_job);
                }
            });
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("branches")
                .selected_text(self.selected.clone())
                .show_ui(ui, |ui| {
                    for b in &self.branches {
                        let label = if b.local {
                            b.name.clone()
                        } else {
                            format!("{} (remote)", b.name)
                        };
                        ui.selectable_value(&mut self.selected, b.name.clone(), label);
                    }
                });
            ui.add_enabled_ui(idle, |ui| {
                if ui.button("Switch").clicked() {
                    if let Some(b) = self
                        .branches
                        .iter()
                        .find(|b| b.name == self.selected)
                        .cloned()
                    {
                        self.job("Switch", move |c, s, tx| switch_job(c, s, tx, &b));
                    }
                }
            });
        });
    }

    fn build_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Rebuild");
        ui.horizontal(|ui| {
            ui.add_enabled_ui(self.busy.is_none(), |ui| {
                let t = [
                    (
                        "Rebuild daemon",
                        Targets {
                            daemon: true,
                            ..Default::default()
                        },
                    ),
                    (
                        "Rebuild desk",
                        Targets {
                            desk: true,
                            ..Default::default()
                        },
                    ),
                    (
                        "Rebuild web",
                        Targets {
                            web: true,
                            ..Default::default()
                        },
                    ),
                    ("Rebuild all", Targets::all()),
                ];
                for (label, targets) in t {
                    if ui.button(label).clicked() {
                        self.job(label, move |c, s, tx| builder::rebuild(targets, c, s, tx));
                    }
                }
            });
        });
        if let Some(b) = &self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(b);
            });
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let d = &mut self.draft;
        for (label, val) in [
            ("repo_root", &mut d.repo_root),
            ("daemon_pid_file", &mut d.daemon_pid_file),
            ("gateway_dir", &mut d.gateway_dir),
            ("skill_root", &mut d.skill_root),
            ("vault", &mut d.vault),
            ("source_root", &mut d.source_root),
            ("ui_dir", &mut d.ui_dir),
            ("ui_token_file", &mut d.ui_token_file),
            ("bin_dir", &mut d.bin_dir),
            ("daemon_url", &mut d.daemon_url),
            ("web_cmd", &mut d.web_cmd),
            ("web_url", &mut d.web_url),
        ] {
            ui.horizontal(|ui| {
                ui.label(format!("{label:<16}"));
                ui.text_edit_singleline(val);
            });
        }
        ui.checkbox(&mut d.lan_access, "lan_access (bind 0.0.0.0 + UI token)");
        ui.horizontal(|ui| {
            ui.label("desk_args       ");
            ui.text_edit_singleline(&mut self.draft_args);
        });
        ui.horizontal(|ui| {
            ui.label("autostart");
            ui.checkbox(&mut d.autostart.daemon, "daemon");
            ui.checkbox(&mut d.autostart.web, "web");
            ui.checkbox(&mut d.autostart.desk, "desk");
        });
        ui.checkbox(
            &mut d.auto_update_on_start,
            "Mettre à jour automatiquement au démarrage",
        );
        if ui.button("Save settings").clicked() {
            self.draft.desk_args = crate::spec::split_args(&self.draft_args);
            match self.draft.save() {
                Ok(()) => log(&self.tx, "[launcher] settings saved"),
                Err(e) => log(&self.tx, format!("[launcher] save failed: {e}")),
            }
            *self.cfg.lock().unwrap_or_else(|e| e.into_inner()) = self.draft.clone();
            self.tails = build_tails(&self.draft);
            self.refresh_git();
        }
    }
}

fn update_job(c: &Config, s: &Services, tx: &Tx) {
    let root = &c.repo_root;
    if git::info(root).dirty {
        log(tx, "[git] working tree is dirty: update refused");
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
        log(tx, "[git] working tree is dirty: switch refused");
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
        log(tx, "[git] HEAD unchanged");
        return;
    }
    let paths = git::changed(&c.repo_root, old, &new);
    log(tx, format!("[git] {} file(s) changed", paths.len()));
    let t = Targets::from_paths(&paths);
    if t.is_empty() {
        log(tx, "[git] nothing to rebuild");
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
        // Tail the service logs only during an operation (and its settle window), and only
        // while the window is visible; the gate says when to come back, idle = never.
        if !ctx.input(|i| i.viewport().minimized).unwrap_or(false) {
            if let Some(d) = self.poll_tails() {
                ctx.request_repaint_after(d);
            }
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            if self.exit_phase == Phase::Stopping {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("arrêt en cours…");
                });
            }
            self.services_ui(ui);
            ui.separator();
            self.git_ui(ui);
            ui.separator();
            self.build_ui(ui);
            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.stop_on_exit, "stop services on exit");
                if ui.button("Settings").clicked() {
                    self.show_settings = !self.show_settings;
                }
                if ui.button("Clear log").clicked() {
                    self.lines.clear();
                }
                if ui.button("Quit launcher").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            if self.show_settings {
                ui.separator();
                self.settings_ui(ui);
            }
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false; 2])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for l in &self.lines {
                        ui.add(
                            egui::Label::new(egui::RichText::new(l).monospace())
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    }
                });
        });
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
