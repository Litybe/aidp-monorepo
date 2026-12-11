//! `Cx`: everything a page needs, handed to `XPage::ui(&mut self, ui, cx)` each frame.
use crate::actions::{ActionState, Actions};
use crate::api::client::{Client, Method};
use crate::config::Prefs;
use crate::nav::{Nav, Route};
use crate::realtime::{Phase, Realtime, SessionStream, Streams};
use crate::store::{Query, Store};
use crate::theme::Theme;
use crate::ui::{self, images::ImageCache, toasts::Toasts};
use serde::de::DeserializeOwned;
use serde_json::Value;

/// What a page asks of the shell; handled after the frame (dialogs by `Shell`, connection by `App`).
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    NewRun,
    TicketRun(String),
    /// Change daemon URL / token (`None`: keep the current one) and reconnect.
    Connect {
        url: String,
        token: Option<String>,
        remember: bool,
    },
    Logout,
    Pane(crate::panes::PaneCmd),
    /// Open `route` in a new pane to the right of the focused one (`session`: queued for its Sessions page).
    Beside {
        route: Route,
        session: Option<crate::nav::SessionRequest>,
    },
}

pub struct Cx<'a> {
    pub ctx: &'a egui::Context,
    /// Query cache (`get`, `invalidate`, `retry`).
    pub store: &'a mut Store,
    /// POST/PUT/PATCH actions with pending/done/failed state.
    pub actions: &'a mut Actions,
    pub toasts: &'a mut Toasts,
    pub nav: &'a mut Nav,
    pub images: &'a mut ImageCache,
    pub streams: &'a mut Streams,
    /// Raw client, for the rare direct (blocking!) call: prefer `store` / `actions`.
    pub client: &'a Client,
    pub realtime: &'a Realtime,
    /// Selected project id (top bar selector), if any.
    pub project: &'a mut Option<String>,
    pub theme: &'static Theme,
    pub prefs_store: &'a mut Prefs,
    pub requests: &'a mut Vec<Request>,
}

impl Cx<'_> {
    /// Cached `GET /api<path>` under `key`; see `store::Store::get`.
    pub fn get<T: DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        key: &str,
        path: &str,
    ) -> Query<T> {
        self.store.get(key, path)
    }

    /// Project to scope gateway calls with: the selected one, `""` when the gateway can
    /// pick alone (at most one project registered), `None` when the user must choose.
    pub fn scope(&mut self) -> Option<String> {
        if let Some(p) = self.project.clone() {
            return Some(p);
        }
        let n = self
            .get::<crate::api::types::List<crate::api::types::Project>>(
                crate::api::keys::PROJECTS,
                "/projects",
            )
            .data?
            .0
            .len();
        (n <= 1).then(String::new)
    }

    /// Empty state of a project-scoped page: asks for a project and sets `cx.project`.
    pub fn pick_project(&mut self, ui: &mut egui::Ui) {
        ui::muted(ui, "Choisis un projet dans la barre du haut.");
        let list = self
            .get::<crate::api::types::List<crate::api::types::Project>>(
                crate::api::keys::PROJECTS,
                "/projects",
            )
            .data;
        egui::ComboBox::from_id_salt("pick-project")
            .selected_text("Projet…")
            .show_ui(ui, |ui| {
                for p in list.as_deref().map_or(&[][..], |l| &l.0[..]) {
                    ui.selectable_value(&mut *self.project, Some(p.id.clone()), &p.name);
                }
            });
    }

    pub fn invalidate(&mut self, prefix: &str) {
        self.store.invalidate(prefix);
    }

    /// Flow pause / resume are reversible: remembered for Ctrl+Z (other paths are ignored).
    fn record(&mut self, path: &str) {
        if let Some((label, inverse)) = crate::undo::flow_toggle(path) {
            self.nav.hist.push(
                label,
                crate::undo::Op::Post(inverse),
                crate::undo::Op::Post(path.into()),
            );
        }
    }

    pub fn post(&mut self, id: &str, path: &str, body: Option<Value>, ok_msg: Option<&str>) {
        self.record(path);
        self.actions.send(id, Method::Post, path, body, ok_msg);
    }
    pub fn put(&mut self, id: &str, path: &str, body: Option<Value>, ok_msg: Option<&str>) {
        self.actions.send(id, Method::Put, path, body, ok_msg);
    }
    pub fn patch(&mut self, id: &str, path: &str, body: Option<Value>, ok_msg: Option<&str>) {
        self.actions.send(id, Method::Patch, path, body, ok_msg);
    }
    pub fn delete(&mut self, id: &str, path: &str, body: Option<Value>, ok_msg: Option<&str>) {
        self.actions.send(id, Method::Delete, path, body, ok_msg);
    }
    pub fn action_state(&self, id: &str) -> ActionState {
        self.actions.state(id)
    }
    /// Button bound to a POST (pending "…", success "✓", error toast). True when clicked.
    pub fn action_button(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        label: &str,
        path: &str,
        body: Option<Value>,
        ok_msg: Option<&str>,
    ) -> bool {
        let clicked = ui::action_button(
            ui,
            self.actions,
            id,
            label,
            Method::Post,
            path,
            body,
            ok_msg,
        );
        if clicked {
            self.record(path);
        }
        clicked
    }

    pub fn go(&mut self, route: Route) {
        self.nav.go(route);
    }
    pub fn open_issue(&mut self, key: &str) {
        self.nav.open_issue(key);
    }
    pub fn open_issue_beside(&mut self, key: &str) {
        self.request(Request::Beside {
            route: Route::Issue(key.into()),
            session: None,
        });
    }
    pub fn open_session_beside(&mut self, req: crate::nav::SessionRequest) {
        self.request(Request::Beside {
            route: Route::Sessions,
            session: Some(req),
        });
    }
    pub fn pane(&mut self, cmd: crate::panes::PaneCmd) {
        self.request(Request::Pane(cmd));
    }
    pub fn back(&mut self) {
        self.nav.back();
    }

    pub fn toast_ok(&mut self, text: &str) {
        self.toasts.ok(text);
    }

    /// Live stream of a session; reading it each frame keeps it open, a frame without reading closes it.
    pub fn session_stream(&mut self, session_id: &str) -> &SessionStream {
        self.streams.get(session_id)
    }

    pub fn phase(&self) -> Phase {
        self.realtime.phase
    }

    /// Page preferences: `get`/`parse`/`set`/`remove` by string key, saved debounced after a change.
    pub fn prefs(&mut self) -> &mut Prefs {
        self.prefs_store
    }

    fn request(&mut self, r: Request) {
        if !self.requests.contains(&r) {
            self.requests.push(r);
        }
        self.ctx.request_repaint();
    }
    /// Opens the global « Nouveau run » dialog.
    pub fn open_run_dialog(&mut self) {
        self.request(Request::NewRun);
    }
    /// Opens the « Lancer un run… » dialog of ticket `key`.
    pub fn open_ticket_run_dialog(&mut self, key: &str) {
        self.request(Request::TicketRun(key.into()));
    }
    /// Forgets the token and shows the login screen.
    pub fn logout(&mut self) {
        self.request(Request::Logout);
    }
    /// New daemon URL and/or token (`None` keeps the token); saved, then reconnects.
    pub fn connect(&mut self, url: &str, token: Option<String>, remember: bool) {
        self.request(Request::Connect {
            url: url.into(),
            token,
            remember,
        });
    }
}
