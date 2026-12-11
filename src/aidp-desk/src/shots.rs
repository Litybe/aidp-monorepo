//! `AIDP_DESK_SHOTS=<dir>`: visits every route, saves a PNG of each once its queries settle, then exits.
//! Read-only: `api::client::set_read_only` makes the client refuse POST / PUT / PATCH.
use crate::api::{keys, types::List, types::Ticket};
use crate::nav::{Nav, Route, SessionRequest};
use crate::panes::{Dir, Panes};
use crate::store::Store;
use crate::tickets::{column_of, Column, COLUMNS};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static TAB: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Issue tab (index into the page's tab list) forced by the current step.
pub fn forced_tab() -> Option<usize> {
    Some(TAB.load(Ordering::Relaxed)).filter(|t| *t != usize::MAX)
}

const MIN_WAIT: Duration = Duration::from_millis(900);
const MAX_WAIT: Duration = Duration::from_secs(20);
const TAB_NAMES: [&str; 9] = [
    "resume",
    "deroule",
    "activite",
    "pr",
    "artefacts",
    "preuves",
    "hypotheses",
    "journal",
    "couts",
];

enum Step {
    Route(Route, &'static str),
    /// `running`: the first running ticket instead of the first of the board.
    Issue {
        tab: usize,
        running: bool,
    },
    /// 2 panes (board | issue) or 3 (issue | sessions over agents).
    Panes(usize),
    /// `AIDP_DESK_SHOTS_FOLLOW=<daemon id>|<provider>|<cwd>`: the graphic view of a daemon session.
    Follow(String),
}

enum Phase {
    Start,
    Wait(Instant),
    Capture,
}

pub struct Shots {
    dir: PathBuf,
    steps: Vec<Step>,
    i: usize,
    phase: Phase,
    n: usize,
    name: String,
    /// `AIDP_DESK_SHOTS_ONLY=board,issue`: only these views (`home`, `board`, `issue`, `inbox`, ..., `panes`).
    only: Option<String>,
}

impl Shots {
    pub fn from_env() -> Option<Shots> {
        let dir = PathBuf::from(std::env::var_os("AIDP_DESK_SHOTS")?);
        std::fs::create_dir_all(&dir).ok()?;
        crate::api::client::set_read_only();
        if let Ok(spec) = std::env::var("AIDP_DESK_SHOTS_FOLLOW") {
            return Some(Shots {
                dir,
                steps: vec![Step::Follow(spec)],
                i: 0,
                phase: Phase::Start,
                n: 0,
                name: String::new(),
                only: None,
            });
        }
        let mut steps = vec![
            Step::Route(Route::Home, "home"),
            Step::Route(Route::Board, "board"),
        ];
        // The first board ticket may have no flow (only 2 tabs); the running one has all 8.
        steps.extend([0, 8].map(|tab| Step::Issue {
            tab,
            running: false,
        }));
        steps.extend((0..9).map(|tab| Step::Issue { tab, running: true }));
        steps.extend([
            Step::Route(Route::Agents, "agents"),
            Step::Route(Route::Sessions, "sessions"),
            Step::Route(Route::Inbox, "inbox"),
            Step::Route(Route::Unity, "unity"),
            Step::Route(Route::Budget, "budget"),
            Step::Route(Route::Memory, "memory"),
            Step::Route(Route::Art, "art"),
            Step::Route(Route::Settings, "settings"),
            Step::Panes(2),
            Step::Panes(3),
        ]);
        Some(Shots {
            dir,
            steps,
            i: 0,
            phase: Phase::Start,
            n: 0,
            name: String::new(),
            only: std::env::var("AIDP_DESK_SHOTS_ONLY").ok(),
        })
    }

    fn ticket(store: &mut Store, running: bool) -> Option<String> {
        if let Ok(k) = std::env::var("AIDP_DESK_SHOTS_TICKET") {
            return Some(k);
        }
        let q = store.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");
        let list = &q.data.as_ref()?.0;
        if running {
            return list
                .iter()
                .find(|t| {
                    t.flow_summary
                        .as_ref()
                        .is_some_and(|f| f.status == "running")
                })
                // else a blocked / to-merge one: it still has a flow to show.
                .or_else(|| {
                    list.iter()
                        .find(|t| matches!(column_of(t), Some(Column::Blocked | Column::Merge)))
                })
                .map(|t| t.key.clone());
        }
        COLUMNS
            .iter()
            .find_map(|c| list.iter().find(|t| column_of(t) == Some(*c)))
            .map(|t| t.key.clone())
    }

    /// `AIDP_DESK_START=board|issue:<key>` (measurements): the route shown at startup.
    pub fn apply_start(nav: &mut Nav) {
        if let Some(t) = std::env::var("AIDP_DESK_TAB")
            .ok()
            .and_then(|t| t.parse().ok())
        {
            TAB.store(t, Ordering::Relaxed);
        }
        match std::env::var("AIDP_DESK_START").as_deref() {
            Ok("board") => nav.go(Route::Board),
            Ok(s) => {
                if let Some(k) = s.strip_prefix("issue:") {
                    nav.go(Route::Board);
                    nav.open_issue(k);
                }
            }
            Err(_) => {}
        }
    }

    /// Call at the end of each frame.
    pub fn step(
        &mut self,
        ctx: &egui::Context,
        nav: &mut Nav,
        store: &mut Store,
        panes: &mut Panes,
    ) {
        ctx.request_repaint_after(Duration::from_millis(100));
        let Some(step) = self.steps.get(self.i) else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        match self.phase {
            Phase::Start => {
                let kind = match step {
                    Step::Route(_, n) => n,
                    Step::Issue { .. } => "issue",
                    Step::Panes(_) => "panes",
                    Step::Follow(_) => "conversation",
                };
                if self
                    .only
                    .as_deref()
                    .is_some_and(|o| !o.split(',').any(|k| k == kind))
                {
                    self.i += 1;
                    return;
                }
                match step {
                    Step::Route(r, name) => {
                        TAB.store(usize::MAX, Ordering::Relaxed);
                        nav.go(r.clone());
                        self.name = (*name).into();
                    }
                    Step::Issue { tab, running } => {
                        let Some(key) = Self::ticket(store, *running) else {
                            self.i += 1;
                            return;
                        };
                        TAB.store(*tab, Ordering::Relaxed);
                        if nav.route != Route::Issue(key.clone()) {
                            nav.go(Route::Board);
                            nav.open_issue(&key);
                        }
                        self.name = format!(
                            "issue-{}{}-{}",
                            key,
                            if *running { "-running" } else { "" },
                            TAB_NAMES[*tab]
                        );
                    }
                    Step::Follow(spec) => {
                        let mut p = spec.splitn(3, '|');
                        let (daemon, provider, cwd) = (p.next(), p.next(), p.next());
                        nav.go(Route::Sessions);
                        nav.pending_session = Some(SessionRequest::Follow {
                            cwd: cwd.unwrap_or_default().into(),
                            provider: provider.unwrap_or_default().into(),
                            id: "shots".into(),
                            daemon: daemon.unwrap_or_default().into(),
                            title: "Conversation".into(),
                        });
                        self.name = "conversation".into();
                    }
                    Step::Panes(n) => {
                        let Some(key) = Self::ticket(store, true) else {
                            return;
                        };
                        TAB.store(usize::MAX, Ordering::Relaxed);
                        *nav = Nav::default();
                        *panes = Panes::restore(None, nav);
                        if *n == 2 {
                            nav.go(Route::Board);
                            panes.open(Dir::Right, Route::Issue(key), None, nav);
                        } else {
                            nav.go(Route::Board);
                            nav.open_issue(&key);
                            let sh = SessionRequest::Shell {
                                input: Some("echo ok\r".into()),
                            };
                            panes.open(Dir::Right, Route::Sessions, Some(sh), nav);
                            panes.open(Dir::Down, Route::Agents, None, nav);
                        }
                        self.name = format!("panes{n}");
                    }
                }
                self.phase = Phase::Wait(Instant::now());
            }
            Phase::Wait(t0) => {
                let min = if matches!(step, Step::Follow(_)) {
                    Duration::from_secs(15)
                } else if matches!(step, Step::Panes(_)) {
                    Duration::from_millis(3000)
                } else {
                    MIN_WAIT
                };
                let age = t0.elapsed();
                if age >= MAX_WAIT || (age >= min && !store.busy()) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    self.phase = Phase::Capture;
                }
            }
            Phase::Capture => {
                let shot = ctx.input(|i| {
                    i.raw.events.iter().find_map(|e| match e {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(img) = shot {
                    self.n += 1;
                    let path = self.dir.join(format!("{:02}-{}.png", self.n, self.name));
                    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let _ = image::save_buffer(
                        &path,
                        &rgba,
                        img.width() as u32,
                        img.height() as u32,
                        image::ColorType::Rgba8,
                    );
                    self.i += 1;
                    self.phase = Phase::Start;
                }
            }
        }
    }
}
