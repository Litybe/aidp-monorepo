//! Route `Issue(key)`: ticket page (header, gate, tabs). Port of `aidp-studio/src/pages/issue/**`.
//! Pure logic lives in `liveness`, `flow`, `unblock`, `merge`, `pr`, `cost`, `ticket`, `util` (unit tested).
pub(crate) mod actions;
mod activity;
mod cost;
mod diff_logic;
mod diff_view;
mod flow;
mod header;
pub mod liveness;
mod merge;
mod merge_ui;
mod pr;
mod pr_logic;
mod pr_tab;
pub use pr_tab::board_attention;
mod tabs;
mod ticket;
mod timeline;
pub(crate) mod unblock;
pub mod util;

use crate::api::types::issue::{IssueFlow, TicketCostSummary, TicketPr};
use crate::api::types::TicketDetail;
use crate::cx::Cx;
use crate::format::{datetime_iso, elapsed, now_ms};
use crate::store::State;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use egui_commonmark::CommonMarkCache;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Resume,
    Deroule,
    Activite,
    Pr,
    Artefacts,
    Preuves,
    Hypotheses,
    Journal,
    Couts,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Resume => "Résumé",
            Tab::Deroule => "Déroulé",
            Tab::Activite => "Activité",
            Tab::Pr => "PR",
            Tab::Artefacts => "Artefacts",
            Tab::Preuves => "Preuves",
            Tab::Hypotheses => "Hypothèses",
            Tab::Journal => "Journal",
            Tab::Couts => "Coûts",
        }
    }
}

const FLOW_TABS: [Tab; 9] = [
    Tab::Resume,
    Tab::Deroule,
    Tab::Activite,
    Tab::Pr,
    Tab::Artefacts,
    Tab::Preuves,
    Tab::Hypotheses,
    Tab::Journal,
    Tab::Couts,
];
const NO_FLOW_TABS: [Tab; 3] = [Tab::Resume, Tab::Pr, Tab::Couts];

/// The tab shown while the user has not picked one: the live session when the agent runs, else the summary.
pub fn default_tab(has_flow: bool, session_running: bool) -> Tab {
    if has_flow && session_running {
        Tab::Activite
    } else {
        Tab::Resume
    }
}

/// The picked tab if the page still offers it, else the default one.
pub fn selected_tab(picked: Option<Tab>, has_flow: bool, session_running: bool) -> Tab {
    let available: &[Tab] = if has_flow { &FLOW_TABS } else { &NO_FLOW_TABS };
    picked
        .filter(|t| available.contains(t))
        .unwrap_or_else(|| default_tab(has_flow, session_running))
}

#[derive(Default)]
pub struct IssuePage {
    key: String,
    /// Route was the `KEY#pr` form: a switch between `KEY` and `KEY#pr` resets the tab.
    pr_only: bool,
    md: CommonMarkCache,
    tab: Option<Tab>,
    actions: actions::ActionsState,
    timeline: timeline::TimelineState,
    activity: activity::ActivityState,
    tabs: tabs::TabsState,
    merge: merge_ui::MergeState,
    pr_tab: pr_tab::PrTabState,
}

impl IssuePage {
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(key) = cx.nav.issue_key().map(str::to_string) else {
            return;
        };
        let pr_only = cx.nav.issue_pr_only();
        if self.key != key || self.pr_only != pr_only {
            *self = IssuePage {
                key: key.clone(),
                pr_only,
                tab: pr_only.then_some(Tab::Pr),
                ..Default::default()
            };
        }
        let enc = util::enc(&key);
        let tq =
            cx.get::<TicketDetail>(&format!("tickets/one/{key}/p"), &format!("/tickets/{enc}"));
        let Some(detail) = tq.data.clone() else {
            match &tq.error {
                Some(e) if e.is_not_found() => {
                    ui.add_space(40.0);
                    ui.vertical_centered(|ui| {
                        ui.colored_label(Tone::Danger.color(), format!("Issue {key} introuvable."));
                    });
                }
                Some(e) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Tone::Danger.color(), format!("Issue illisible : {e}"));
                        if ui.button("Réessayer").clicked() {
                            cx.store.retry(&format!("tickets/one/{key}/p"));
                        }
                    });
                }
                None => ui::muted(ui, "Chargement…"),
            }
            return;
        };
        let ticket = &detail.ticket;
        let fq = cx.get::<IssueFlow>(&format!("flow/{key}/i"), &format!("/flows/{enc}"));
        let flow: Option<Arc<IssueFlow>> = fq.data.clone();
        let flow_error = match (&fq.error, fq.state) {
            (Some(e), State::Error) if e.is_not_found() => {
                Some((false, "Pas de flow actif pour cette issue.".to_string()))
            }
            (Some(e), State::Error) => Some((true, format!("Flow illisible : {e}"))),
            _ => None,
        };
        let pr_q = cx.get::<TicketPr>(
            &format!("tickets/pr/{key}/p"),
            &format!("/tickets/{enc}/pr"),
        );
        let cost_q = cx.get::<TicketCostSummary>(
            &format!("tickets/cost/{key}/s"),
            &format!("/tickets/{enc}/cost"),
        );
        let pr = pr_q.data.clone();
        let pr_facts = pr::pr_facts(pr.as_deref(), flow.as_deref());
        let pr_attention = pr_facts.number.is_some_and(|n| {
            !pr_logic::pr_fingerprints(&pr_tab::attention_query(cx).items, &pr_facts.repo, n)
                .is_empty()
        });
        let now = now_ms();

        // Current session: liveness for the header and the default tab.
        let refs = flow.as_deref().map(flow::session_refs).unwrap_or_default();
        let current_id = refs.first().map(|r| r.id.clone());
        let act = current_id
            .as_deref()
            .map(|id| activity::load(cx, id, false, false));
        let liveness = act.as_ref().map(|a| a.liveness(now));
        if let Some(a) = &act {
            activity::schedule_flip(cx.ctx, a, now);
        }
        let facts = flow.as_deref().map(unblock::facts_of);
        let stuck = facts
            .as_ref()
            .is_some_and(|f| unblock::is_flow_stuck(f, now));
        if let Some(ms) = facts.as_ref().and_then(|f| unblock::stuck_in_ms(f, now)) {
            cx.ctx
                .request_repaint_after(Duration::from_millis(ms as u64));
        }
        let recovery = unblock::recovery_of(ticket, facts.as_ref(), stuck);
        actions::drive_chain(cx, &mut self.actions, facts.as_ref(), &key);

        let running = act
            .as_ref()
            .and_then(|a| a.rec.as_ref())
            .is_some_and(|r| crate::session_status::is_live(&r.status));
        if let Some(i) = crate::shots::forced_tab() {
            self.tab = FLOW_TABS.get(i).copied();
        }
        let selected = selected_tab(self.tab, flow.is_some(), running);
        let available: &[Tab] = if flow.is_some() {
            &FLOW_TABS
        } else {
            &NO_FLOW_TABS
        };

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                header::header(
                    ui,
                    cx,
                    &mut self.actions,
                    &header::HeaderIn {
                        ticket,
                        flow: flow.as_deref(),
                        liveness: if act.as_ref().is_some_and(|a| a.rec.is_some()) {
                            liveness
                        } else {
                            None
                        },
                        pr: pr.as_deref(),
                        cost: cost::cost_label(cost_q.data.as_deref()),
                        recovery: &recovery,
                    },
                );
                if let Some((danger, msg)) = &flow_error {
                    if *danger {
                        ui.colored_label(Tone::Danger.color(), msg);
                    } else {
                        ui::muted(ui, msg);
                    }
                }
                if let Some(f) = &flow {
                    actions::gate_card(ui, cx, f);
                }
                ui.add_space(theme::GAP);
                let attention = |tab: Tab| -> Option<&'static str> {
                    match tab {
                        Tab::Resume if recovery.needed => Some("À débloquer"),
                        Tab::Deroule if flow.as_deref().is_some_and(flow::has_blocked_step) => {
                            Some("Étape bloquée ou en attente de décision")
                        }
                        Tab::Activite
                            if liveness.is_some_and(liveness::Liveness::needs_attention) =>
                        {
                            Some(if act.as_ref().is_some_and(|a| a.awaiting_reply) {
                                "L'agent attend une réponse"
                            } else {
                                "Session à vérifier"
                            })
                        }
                        Tab::Pr if pr_attention => Some("La PR demande votre attention"),
                        _ => None,
                    }
                };
                let marks: Vec<_> = available.iter().map(|t| (*t, attention(*t))).collect();
                tab_bar(ui, &mut self.tab, selected, &marks);
                ui.add_space(theme::GAP);
                let body = detail.body.as_str();
                match selected {
                    Tab::Resume => self.summary(
                        ui,
                        cx,
                        ticket,
                        body,
                        flow.as_deref(),
                        pr.as_deref(),
                        pr_q.state == State::Loading,
                        &facts,
                        &recovery,
                    ),
                    Tab::Couts => cost::cost_tab(ui, cx, &key),
                    Tab::Pr => {
                        if !cx.nav.issue_pr_only()
                            && ui
                                .button("Ouvrir dans un volet")
                                .on_hover_text("La PR seule, sur tout un volet")
                                .clicked()
                        {
                            cx.open_issue_beside(&format!("{key}#pr"));
                        }
                        pr_tab::pr_tab(
                            ui,
                            cx,
                            &mut self.pr_tab,
                            &mut self.md,
                            &mut self.merge,
                            &key,
                            flow.as_deref(),
                            &pr_facts,
                        )
                    }
                    tab => {
                        let Some(f) = flow.as_deref() else { return };
                        match tab {
                            Tab::Deroule => {
                                timeline::timeline(
                                    ui,
                                    cx,
                                    &mut self.timeline,
                                    &mut self.activity,
                                    f,
                                    now,
                                );
                                ui.add_space(theme::GAP);
                                timeline::doctor_panel(ui, cx, &f.key);
                            }
                            Tab::Activite => activity::activity_tab(
                                ui,
                                cx,
                                &mut self.activity,
                                f,
                                current_id.as_deref(),
                            ),
                            Tab::Artefacts => tabs::artifacts_tab(
                                ui,
                                cx,
                                &mut self.tabs,
                                &mut self.md,
                                &flow::run_ids_of(f),
                            ),
                            Tab::Preuves => tabs::proofs_tab(ui, cx, &flow::run_ids_of(f)),
                            Tab::Hypotheses => tabs::assumptions_tab(ui, cx, &flow::run_ids_of(f)),
                            Tab::Journal => tabs::journal_tab(ui, cx, &f.key),
                            Tab::Resume | Tab::Couts | Tab::Pr => {}
                        }
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn summary(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        ticket: &crate::api::types::Ticket,
        body: &str,
        flow: Option<&IssueFlow>,
        pr: Option<&TicketPr>,
        pr_loading: bool,
        facts: &Option<unblock::FlowFacts>,
        recovery: &unblock::Recovery,
    ) {
        let t = theme::get();
        let now = now_ms();
        let lane = match ticket.phase.as_deref() {
            Some("to-test" | "testing") => Some("test"),
            Some("dev") => Some("dev"),
            _ => None,
        };
        ui.horizontal_wrapped(|ui| {
            let small = |ui: &mut Ui, s: String, mono: bool| {
                let r = RichText::new(s).small().color(t.ink_muted);
                ui.label(if mono { r.monospace() } else { r });
            };
            if let Some(f) = flow {
                small(ui, f.def.id.clone(), true);
                small(ui, flow::flow_label(&f.status).to_string(), false);
            } else {
                small(ui, ticket.status.clone(), true);
            }
            if let Some(l) = lane {
                ui::pill(ui, &format!("voie {l}"), Tone::Muted);
            }
            if let Some(s) = flow.and_then(|f| f.started_at.as_deref()) {
                let end = flow.and_then(|f| f.ended_at.as_deref());
                small(
                    ui,
                    format!(
                        "{} · début {}",
                        elapsed(Some(s), end, now),
                        datetime_iso(Some(s))
                    ),
                    false,
                );
            }
            if let Some(m) = &ticket.milestone {
                small(ui, m.title.clone(), false);
            }
            if let Some(p) = pr.filter(|p| p.number.is_some()) {
                let mut s = p
                    .state
                    .as_ref()
                    .map_or(String::new(), |s| format!("PR {s}"));
                if let Some(a) = p.additions {
                    s.push_str(&format!(" · +{a} −{}", p.deletions.unwrap_or(0)));
                }
                if let Some(n) = p.changed_files {
                    s.push_str(&format!(" · {n} fichiers"));
                }
                small(ui, s, false);
            }
        });
        actions::unblock_block(
            ui,
            cx,
            &mut self.actions,
            ticket,
            facts.as_ref(),
            flow,
            recovery,
        );
        actions::force_move(ui, cx, &mut self.actions, ticket);
        ui.add_space(theme::GAP);
        if let Some(f) = flow {
            if let Some(cur) = f.current.as_deref() {
                let st = f.steps.get(cur).map(|s| s.status.as_str());
                if unblock::is_step_unblockable(&f.status, st) {
                    actions::step_actions(ui, cx, &f.key, cur);
                    ui.add_space(theme::GAP);
                }
            }
            if merge_ui::is_merge_pending(f)
                || ticket::column_of(ticket) == Some(ticket::Column::Merge)
            {
                merge_ui::merge_overview(ui, cx, &mut self.merge, ticket, f, body, pr, pr_loading);
            }
        }
        if !body.is_empty() {
            ui::card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Description de l'issue").family(crate::theme::bold_family()),
                );
                util::markdown(ui, &mut self.md, body);
            });
        }
    }
}

/// Underline tab bar; a dot marks a tab that needs a human. Writes the pick into `picked`.
fn tab_bar(
    ui: &mut Ui,
    picked: &mut Option<Tab>,
    selected: Tab,
    tabs: &[(Tab, Option<&'static str>)],
) {
    let row = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (tab, attention) in tabs {
            let r = ui::tab_item(ui, *tab == selected, tab.label(), attention.is_some());
            if let Some(why) = attention {
                r.clone().on_hover_text(*why);
            }
            if r.clicked() {
                *picked = Some(*tab);
            }
        }
    });
    ui::tab_rule(ui, row.response.rect.bottom());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_tab_follows_the_live_session() {
        assert_eq!(default_tab(true, true), Tab::Activite);
        assert_eq!(default_tab(true, false), Tab::Resume);
        assert_eq!(default_tab(false, true), Tab::Resume);
    }

    #[test]
    fn a_picked_tab_the_page_does_not_offer_falls_back() {
        assert_eq!(selected_tab(Some(Tab::Journal), true, false), Tab::Journal);
        assert_eq!(selected_tab(Some(Tab::Journal), false, false), Tab::Resume);
        assert_eq!(selected_tab(Some(Tab::Couts), false, true), Tab::Couts);
        assert_eq!(selected_tab(None, true, true), Tab::Activite);
        assert_eq!(FLOW_TABS.map(Tab::label)[8], "Coûts");
    }
}
