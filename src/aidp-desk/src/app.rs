//! The eframe app: owns every service, pumps worker results once per frame, draws shell + page.
use crate::actions::{self, Actions};
use crate::api::client::Client;
use crate::api::jobs::Jobs;
use crate::api::{keys, types::GatewayStatus};
use crate::config::Config;
use crate::cx::Cx;
use crate::nav::Nav;
use crate::pages::Pages;
use crate::realtime::{Realtime, Streams};
use crate::shell::Shell;
use crate::store::{State, Store};
use crate::theme;
use crate::ui::{images, images::ImageCache, toasts::Toasts};
use std::rc::Rc;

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
    pages: Pages,
    project: Option<String>,
}

impl App {
    /// `cfg` already has the CLI overrides applied.
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: Config) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::apply(&ctx);
        let client = Client::new(&cfg.url, cfg.token.clone());
        let jobs = Rc::new(Jobs::new(client.clone(), ctx.clone()));
        App {
            project: cfg.project.clone(),
            store: Store::new(jobs.clone()),
            actions: Actions::new(jobs.clone()),
            images: ImageCache::new(jobs.clone(), ctx.clone()),
            streams: Streams::new(client.clone(), ctx.clone()),
            rt: Realtime::start(client.clone(), ctx),
            toasts: Toasts::default(),
            nav: Nav::default(),
            shell: Shell::default(),
            pages: Pages::default(),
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
        self.store.gc();
        self.actions.gc();
        self.rt.poll(&mut self.store);
    }

    fn login(&mut self, token: String, remember: bool) {
        self.cfg.token = Some(token.clone());
        self.cfg.remember = remember;
        self.cfg.save();
        self.client.set_auth(&self.cfg.url, Some(token));
        self.store.invalidate_all();
        self.rt.restart();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        theme::get().canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump();
        self.shell.handle_keys(ctx, &mut self.nav);

        if self.client.unauthorized() {
            if let Some((token, remember)) = self.shell.login(ctx) {
                self.login(token, remember);
            }
            self.toasts.show(ctx);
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
            return;
        }

        let App {
            pages,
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
        };
        shell.topbar(ctx, &mut cx);
        shell.sidebar(ctx, &mut cx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::get().canvas)
                    .inner_margin(theme::PAD as i8),
            )
            .show(ctx, |ui| pages.show(ui, &mut cx));
        shell.palette(ctx);
        self.toasts.show(ctx);
        self.streams.sweep();
        if self.project != self.cfg.project {
            self.cfg.project = self.project.clone();
            self.cfg.save();
        }
    }
}
