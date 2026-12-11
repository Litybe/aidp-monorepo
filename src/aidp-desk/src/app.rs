//! The eframe app: owns every service, pumps worker results once per frame, draws shell + page.
use crate::actions::{self, Actions};
use crate::api::client::Client;
use crate::api::jobs::Jobs;
use crate::api::{keys, types::GatewayStatus};
use crate::config::{Config, Prefs};
use crate::cx::{Cx, Request};
use crate::nav::Nav;
use crate::panes::{self, Panes};
use crate::realtime::{Realtime, Streams};
use crate::shell::Shell;
use crate::store::{State, Store};
use crate::theme;
use crate::ui::{images, images::ImageCache, toasts::Toasts};
use std::rc::Rc;

/// Win11 DWM: dark native caption in the theme colors. Errors ignored (Win10 lacks 34-36).
#[cfg(windows)]
fn tint_title_bar(cc: &eframe::CreationContext<'_>) {
    use eframe::egui::Color32;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, v: *const u32, size: u32) -> i32;
    }
    let Ok(h) = cc.window_handle() else { return };
    let RawWindowHandle::Win32(w) = h.as_raw() else {
        return;
    };
    let hwnd = w.hwnd.get();
    let bgr = |c: Color32| u32::from(c.r()) | u32::from(c.g()) << 8 | u32::from(c.b()) << 16;
    let t = theme::get();
    for (attr, v) in [
        (20, 1),
        (35, bgr(t.canvas)),
        (36, bgr(t.ink_soft)),
        (34, bgr(t.line)),
    ] {
        // SAFETY: valid HWND of our window, pointer to a live u32 of the stated size.
        unsafe { DwmSetWindowAttribute(hwnd, attr, &v, 4) };
    }
}

pub struct App {
    cfg: Config,
    client: Client,
    jobs: Rc<Jobs>,
    store: Store,
    actions: Actions,
    toasts: Toasts,
    nav: Nav,
    images: ImageCache,
    streams: Streams,
    rt: Realtime,
    shell: Shell,
    panes: Panes,
    project: Option<String>,
    prefs: Prefs,
    requests: Vec<Request>,
    /// Token forgotten from Réglages / the top bar: show the login screen.
    logged_out: bool,
    shots: Option<crate::shots::Shots>,
    notifier: crate::notify::Notifier,
}

impl App {
    /// `cfg` already has the CLI overrides applied.
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::apply(&ctx);
        #[cfg(windows)]
        tint_title_bar(cc);
        let client = Client::new(&cfg.url, cfg.token.clone());
        let jobs = Rc::new(Jobs::new(client.clone(), ctx.clone()));
        let shots = crate::shots::Shots::from_env();
        let mut nav = Nav::default();
        crate::shots::Shots::apply_start(&mut nav);
        let prefs = Prefs::new(cfg.prefs.clone());
        let saved = prefs.get(panes::PREF).filter(|_| shots.is_none());
        let panes = Panes::restore(saved, &mut nav);
        App {
            project: cfg.project.clone(),
            prefs,
            panes,
            requests: Vec::new(),
            logged_out: false,
            notifier: Default::default(),
            shots,
            store: Store::new(jobs.clone()),
            actions: Actions::new(jobs.clone()),
            images: ImageCache::new(jobs.clone(), ctx.clone()),
            streams: Streams::new(client.clone(), ctx.clone()),
            rt: Realtime::start(client.clone(), ctx),
            toasts: Toasts::default(),
            nav,
            shell: Shell::default(),
            jobs,
            client,
            cfg,
        }
    }

    /// Routes finished worker jobs to the store / actions / image cache.
    fn pump(&mut self) {
        for d in self.jobs.drain() {
            if d.key.starts_with(actions::PREFIX) {
                self.actions.finish(d, &mut self.store, &mut self.toasts);
            } else if d.key.starts_with(images::PREFIX) {
                self.images.finish(d);
            } else {
                self.store.finish(d);
            }
        }
        // Flow pause / resume are reversible: remembered for Ctrl+Z once the daemon accepted them.
        for path in self.actions.take_ok_paths() {
            if let Some((label, inverse)) = crate::undo::flow_toggle(&path) {
                self.nav.hist.push(
                    label,
                    crate::undo::Op::Post(inverse),
                    crate::undo::Op::Post(path),
                );
            }
        }
        self.store.gc();
        self.actions.gc();
        self.rt.poll(&mut self.store);
    }

    /// Live events that deserve a Windows toast (and a taskbar flash when the window is in the background).
    fn notify(&mut self, ctx: &egui::Context) {
        use crate::notify::{self as n, PREF_DONE, PREF_WAIT};
        let fresh = self.rt.take_fresh();
        if self.shots.is_some() {
            return;
        }
        // Any Desk window (main or detached pane) having the focus counts.
        let focused = ctx.input(|i| i.raw.viewports.values().any(|v| v.focused == Some(true)));
        let wait_on = self.prefs.parse(PREF_WAIT).unwrap_or(true);
        let done_on = self.prefs.parse(PREF_DONE).unwrap_or(true);
        let now = crate::format::now_ms();
        for e in fresh {
            let shown = self.nav.issue_key().map(str::to_string);
            let Some(note) =
                self.notifier
                    .decide(&e, wait_on, done_on, now, focused, shown.as_deref())
            else {
                continue;
            };
            let summary = note.key.as_deref().and_then(|k| {
                let q = self
                    .store
                    .peek::<crate::api::types::List<crate::api::types::Ticket>>(keys::TICKET_LIST);
                let t = q.data?.0.iter().find(|t| t.key == k)?.summary.clone();
                Some(t)
            });
            let head = match (&note.key, summary) {
                (Some(k), Some(s)) => format!("{k} · {s}"),
                (Some(k), None) => k.clone(),
                _ => "AIDP Desk".to_string(),
            };
            n::toast(&head, &note.what, note.key.as_deref().unwrap_or("aidp"));
            if !focused {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Informational,
                ));
            }
        }
    }

    fn login(&mut self, token: String, remember: bool) {
        self.connect(None, Some(token), remember);
    }

    /// New URL and/or token (`None`: keep), saved, then everything refetched.
    fn connect(&mut self, url: Option<String>, token: Option<String>, remember: bool) {
        if let Some(u) = url {
            self.cfg.url = u.trim().trim_end_matches('/').to_string();
        }
        if token.is_some() {
            self.cfg.token = token;
        }
        self.cfg.remember = remember;
        self.cfg.save();
        self.logged_out = false;
        self.client.set_auth(&self.cfg.url, self.cfg.token.clone());
        self.store.invalidate_all();
        self.rt.restart();
    }

    fn logout(&mut self) {
        self.cfg.token = None;
        self.cfg.save();
        self.client.set_auth(&self.cfg.url, None);
        self.logged_out = true;
        self.store.invalidate_all();
    }

    /// Requests raised by pages during the frame.
    fn handle_requests(&mut self) {
        for r in std::mem::take(&mut self.requests) {
            match r {
                Request::Logout => self.logout(),
                Request::Connect {
                    url,
                    token,
                    remember,
                } => self.connect(Some(url), token, remember),
                Request::Pane(c) => self.panes.run(c, &mut self.nav),
                Request::Beside { route, session } => {
                    self.panes
                        .open(panes::Dir::Right, route, session, &mut self.nav)
                }
                other => self.shell.open(other),
            }
        }
    }

    /// Debounced config save of the page preferences.
    fn flush_prefs(&mut self, ctx: &egui::Context) {
        match self.prefs.flush() {
            Ok(Some(map)) => {
                self.cfg.prefs = map.clone();
                self.cfg.save();
            }
            Ok(None) => {}
            Err(left) => ctx.request_repaint_after(left),
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        theme::get().canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump();
        self.notify(ctx);
        self.shell.handle_keys(ctx, &mut self.nav, &mut self.toasts);

        for c in std::mem::take(&mut self.shell.pane_cmds) {
            self.panes.run(c, &mut self.nav);
        }
        self.handle_requests();
        if self.client.unauthorized() || self.logged_out {
            if let Some((token, remember)) = self.shell.login(ctx) {
                self.login(token, remember);
            }
            self.toasts.show(ctx);
            open_links(ctx);
            return;
        }

        let status = self
            .store
            .get::<GatewayStatus>(keys::GATEWAY_STATUS, "/gateway/status");
        if status.data.is_none()
            && status.state == State::Error
            && status.error.as_ref().is_some_and(|e| e.is_unreachable())
        {
            if self.shell.unreachable(ctx, &self.cfg.url, status.fetching) {
                self.store.retry(keys::GATEWAY_STATUS);
                self.rt.retry_now();
            }
            self.toasts.show(ctx);
            open_links(ctx);
            return;
        }

        self.shell.panes = self.panes.len();
        self.shell.split_stacks = self.panes.split_right_stacks();
        let App {
            panes,
            store,
            actions,
            toasts,
            nav,
            images,
            streams,
            rt,
            shell,
            project,
            client,
            prefs,
            requests,
            ..
        } = self;
        let mut cx = Cx {
            ctx,
            store,
            actions,
            toasts,
            nav,
            images,
            streams,
            client,
            realtime: rt,
            project,
            theme: theme::get(),
            prefs_store: prefs,
            requests,
        };
        panes.tick(&mut cx);
        shell.statusbar(ctx, &mut cx);
        let rows = panes.side_rows(&mut cx);
        shell.sidebar(ctx, &mut cx, rows);
        shell.topbar(ctx, &mut cx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::get().canvas))
            .show(ctx, |ui| panes.show(ui, &mut cx));
        panes.show_detached(&mut cx);
        shell.overlays(ctx, &mut cx);
        shell.text_menu.show(ctx, cx.nav);
        if self.shots.is_none() {
            let layout = self.panes.snapshot(&self.nav);
            self.prefs.set(panes::PREF, &layout);
        }
        self.flush_prefs(ctx);
        self.toasts.show(ctx);
        self.streams.sweep();
        if let Some(s) = &mut self.shots {
            s.step(ctx, &mut self.nav, &mut self.store, &mut self.panes);
        }
        if self.project != self.cfg.project {
            self.cfg.project = self.project.clone();
            self.cfg.save();
        }
        open_links(ctx);
    }
}

/// Opens links emitted by egui (`ctx.open_url`); eframe has no `webbrowser` here.
fn open_links(ctx: &egui::Context) {
    let cmds = ctx.output_mut(|o| std::mem::take(&mut o.commands));
    for c in cmds {
        match c {
            egui::OutputCommand::OpenUrl(open) => {
                crate::pages::issue::util::open_in_browser(&open.url)
            }
            other => ctx.output_mut(|o| o.commands.push(other)),
        }
    }
}
