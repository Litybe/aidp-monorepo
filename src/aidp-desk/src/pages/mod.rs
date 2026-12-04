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
    terminal: terminal::TerminalPage,
}

impl Pages {
    /// `slot`: the pane owning these pages (terminal files are per slot).
    pub fn new(slot: u32) -> Self {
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
            terminal: terminal::TerminalPage::new(slot),
        }
    }

    pub fn tick(&mut self, cx: &mut Cx) {
        self.sessions.tick(cx);
        self.terminal.tick(cx);
    }

    pub fn absorb_live_from(&mut self, other: &mut Pages) {
        self.sessions.absorb_live_from(&mut other.sessions);
        self.terminal.absorb_live_from(&mut other.terminal);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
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
            Route::Terminal => self.terminal.ui(ui, cx),
        }
    }
}
