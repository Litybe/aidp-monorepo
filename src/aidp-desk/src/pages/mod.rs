//! One module per page; registered here once. A page agent only edits its own file(s).
pub mod agents;
pub mod art;
pub mod board;
pub mod budget;
pub mod home;
pub mod inbox;
pub mod issue;
pub mod memory;
pub mod sessions;
pub mod settings;
mod settings_general;
mod settings_projects;
mod settings_providers;
pub mod settings_system;
mod settings_widgets;
pub mod terminal;
pub mod unity;

use crate::cx::Cx;
use crate::nav::Route;

/// « Configuration »: the settings, then the pages that left the sidebar.
const CONFIG_TABS: [(Route, &str); 6] = [
    (Route::Settings, "Réglages"),
    (Route::Agents, "Agents"),
    (Route::Unity, "Unity"),
    (Route::Art, "Art"),
    (Route::Budget, "Budget"),
    (Route::Memory, "Mémoire"),
];

pub struct Pages {
    home: home::HomePage,
    board: board::BoardPage,
    agents: agents::AgentsPage,
    sessions: sessions::SessionsPage,
    issue: issue::IssuePage,
    inbox: inbox::InboxPage,
    unity: unity::UnityPage,
    budget: budget::BudgetPage,
    memory: memory::MemoryPage,
    art: art::ArtPage,
    settings: settings::SettingsPage,
}

impl Pages {
    pub fn new() -> Self {
        Pages {
            home: Default::default(),
            board: Default::default(),
            agents: Default::default(),
            sessions: Default::default(),
            issue: Default::default(),
            inbox: Default::default(),
            unity: Default::default(),
            budget: Default::default(),
            memory: Default::default(),
            art: Default::default(),
            settings: Default::default(),
        }
    }

    pub fn tick(&mut self, cx: &mut Cx) {
        self.sessions.tick(cx);
    }

    pub fn absorb_live_from(&mut self, other: &mut Pages) {
        self.sessions.absorb_live_from(&mut other.sessions);
    }

    /// Ctrl+Z / Ctrl+Y asked since the last frame (consumed here, whatever the focused page).
    pub fn apply_pending_hist(&mut self, cx: &mut Cx) {
        if let Some(redo) = cx.nav.pending_hist.take() {
            self.sessions.apply_hist(cx, redo);
        }
    }

    /// Sidebar rows of the session list (Sessions page of this pane).
    pub fn side_rows(&mut self, cx: &mut Cx) -> &[sessions::SideRow] {
        self.sessions.side_rows(cx)
    }

    /// Tabs shared by the pages that live under « Configuration ».
    fn config_tabs(ui: &mut egui::Ui, cx: &mut Cx) {
        ui.horizontal_wrapped(|ui| {
            for (route, label) in CONFIG_TABS {
                if ui.selectable_label(cx.nav.route == route, label).clicked() {
                    cx.go(route);
                }
            }
        });
        ui.add_space(crate::theme::GAP);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if cx.nav.route.section() == Route::Settings {
            ui.add_space(crate::theme::GAP);
            Self::config_tabs(ui, cx);
        }
        match cx.nav.route {
            Route::Home => crate::ui::centered(ui, 1120.0, |ui| self.home.ui(ui, cx)),
            Route::Board => self.board.ui(ui, cx),
            Route::Agents => {
                crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| self.agents.ui(ui, cx))
            }
            Route::Sessions => self.sessions.ui(ui, cx),
            Route::Issue(_) => {
                crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| self.issue.ui(ui, cx))
            }
            Route::Inbox => {
                crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| self.inbox.ui(ui, cx))
            }
            Route::Unity => {
                crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| self.unity.ui(ui, cx))
            }
            Route::Budget => {
                crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| self.budget.ui(ui, cx))
            }
            Route::Memory => crate::ui::centered(ui, 1120.0, |ui| self.memory.ui(ui, cx)),
            Route::Art => crate::ui::centered(ui, 1120.0, |ui| self.art.ui(ui, cx)),
            Route::Settings => crate::ui::centered(ui, crate::theme::COLUMN_MAX_W, |ui| {
                self.settings.ui(ui, cx)
            }),
        }
    }
}
