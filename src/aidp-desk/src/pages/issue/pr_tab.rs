//! « PR » tab: state, checks, conversation, fix session and files of the ticket's pull request.
use super::merge_ui::{files_section, MergeState};
use super::pr::PrFacts;
use super::pr_logic::*;
use super::util::{enc, markdown};
use crate::actions::ActionState;
use crate::api::types::issue::IssueFlow;
use crate::api::types::pr::{Attention, PrComment, PrDetail, PrStatus, PrThread, ThreadComment};
use crate::cx::Cx;
use crate::format::datetime_iso;
use crate::nav::Route;
use crate::store::State;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use egui_commonmark::CommonMarkCache;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct PrTabState {
    replies: HashMap<String, String>,
    new_comment: String,
    editing: Option<(String, String)>,
    sel_threads: HashSet<String>,
    sel_points: HashSet<String>,
    note: String,
    attention_sent: HashSet<String>,
    sent: HashSet<String>,
    fix_session: Option<String>,
}

pub fn attention_query(cx: &mut Cx) -> std::sync::Arc<Attention> {
    cx.get::<Attention>("prs/attention/unread", "/prs/attention?unread=true")
        .data
        .unwrap_or_default()
}

/// Tickets whose PR has an unread attention signal (the PR list is read only when there is one).
pub fn board_attention(cx: &mut Cx) -> HashSet<String> {
    let items = attention_query(cx);
    if items.items.is_empty() {
        return HashSet::new();
    }
    let prs = cx
        .get::<crate::api::types::pr::SquadPrs>("prs/squad", "/prs")
        .data
        .unwrap_or_default();
    attention_ticket_keys(&items.items, &prs.prs)
}

fn pr_path(verb: &str) -> String {
    format!("/prs/{verb}")
}

fn base(repo: &str, number: u64) -> Value {
    json!({"repo": repo, "number": number})
}

/// A post whose text box empties once the daemon accepted it (and stays on failure).
#[allow(clippy::too_many_arguments)]
fn submit(
    ui: &mut Ui,
    cx: &mut Cx,
    st_sent: &mut HashSet<String>,
    id: &str,
    label: &str,
    text: &mut String,
    path: &str,
    body: Value,
    ok: &str,
) {
    let state = cx.action_state(id);
    if st_sent.contains(id) && state == ActionState::Done {
        st_sent.remove(id);
        text.clear();
    }
    let pending = state == ActionState::Pending;
    if ui
        .add_enabled(
            !pending && !text.trim().is_empty(),
            egui::Button::new(if pending {
                format!("{label} …")
            } else {
                label.into()
            }),
        )
        .clicked()
    {
        st_sent.insert(id.into());
        cx.post(id, path, Some(body), Some(ok));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn pr_tab(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    merge: &mut MergeState,
    key: &str,
    flow: Option<&IssueFlow>,
    facts: &PrFacts,
) {
    let (Some(number), false) = (facts.number, facts.repo.is_empty()) else {
        return ui::muted(ui, "Aucune PR pour cette issue.");
    };
    let repo = facts.repo.as_str();
    let q = cx.get::<PrDetail>(
        &format!("prs/detail/{repo}/{number}"),
        &format!("/prs/detail?repo={}&number={number}", enc(repo)),
    );
    let Some(detail) = q.data.clone() else {
        match &q.error {
            Some(e) => {
                ui.horizontal(|ui| {
                    ui.colored_label(Tone::Danger.color(), format!("PR illisible : {e}"));
                    if ui.button("Réessayer").clicked() {
                        cx.store.retry(&format!("prs/detail/{repo}/{number}"));
                    }
                });
            }
            None => ui::muted(ui, "Chargement de la PR…"),
        }
        return;
    };
    let attention = attention_query(cx);
    let fps: Vec<String> = pr_fingerprints(&attention.items, repo, number)
        .into_iter()
        .filter(|f| !st.attention_sent.contains(*f))
        .map(str::to_string)
        .collect();
    if !fps.is_empty() {
        st.attention_sent.extend(fps.iter().cloned());
        cx.post(
            &format!("attention-read:{repo}#{number}"),
            "/prs/attention/read",
            Some(json!({"fingerprints": fps})),
            None,
        );
    }
    let status = &detail.status;
    let acts = actions_for(status);
    merge.review.can_fix = acts.fix;
    merge.review.detail = Some(detail.clone());
    if std::env::var_os("AIDP_DESK_SHOTS_ANNOTATE").is_some() {
        if let Some(sha) = status.head.sha.as_deref().filter(|s| !s.is_empty()) {
            files_section(ui, cx, merge, repo, number, sha);
        }
        return;
    }
    header(
        ui,
        cx,
        key,
        flow,
        facts,
        status,
        &acts,
        q.state == State::Loading,
    );
    ui.add_space(theme::GAP);
    let w = ui.available_width();
    if w >= 900.0 {
        let right = 300.0;
        let left = w - right - theme::CARD_GAP;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = theme::CARD_GAP;
            ui.allocate_ui_with_layout(
                egui::vec2(left, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    conversation(ui, cx, st, md, &detail, repo, number, &acts);
                    ui.add_space(theme::GAP);
                    fix_panel(ui, cx, st, repo, number, &acts);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(right, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| checks(ui, cx, status, repo, number, acts.fix),
            );
        });
    } else {
        checks(ui, cx, status, repo, number, acts.fix);
        ui.add_space(theme::GAP);
        conversation(ui, cx, st, md, &detail, repo, number, &acts);
        ui.add_space(theme::GAP);
        fix_panel(ui, cx, st, repo, number, &acts);
    }
    ui.add_space(theme::GAP);
    ui::section_title(ui, "Fichiers");
    match status.head.sha.as_deref().filter(|s| !s.is_empty()) {
        Some(sha) => files_section(ui, cx, merge, repo, number, sha),
        None => ui::muted(ui, "Tête de la PR inconnue."),
    }
}

#[allow(clippy::too_many_arguments)]
fn header(
    ui: &mut Ui,
    cx: &mut Cx,
    key: &str,
    flow: Option<&IssueFlow>,
    facts: &PrFacts,
    s: &PrStatus,
    acts: &PrActions,
    refreshing: bool,
) {
    let t = theme::get();
    let (repo, number) = (facts.repo.as_str(), facts.number.unwrap_or(0));
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(format!("#{number} {}", s.title))
                .family(theme::bold_family())
                .size(16.0),
        );
        ui.horizontal_wrapped(|ui| {
            let (l, tone) = state_label(s);
            ui::pill(ui, l, tone);
            let (l, tone) = decision_label(&s.review.decision);
            ui::pill(ui, l, tone);
            match s.mergeable.as_str() {
                "conflicting" => {
                    ui::pill(ui, "Conflits", Tone::Danger);
                }
                "mergeable" => {
                    ui::pill(ui, "Mergeable", Tone::Ok);
                }
                _ => {
                    ui::pill(ui, "Mergeabilité inconnue", Tone::Muted);
                }
            }
            if let Some(n) = s.behind_by.filter(|n| *n > 0) {
                ui::pill(ui, &format!("En retard de {n}"), Tone::Warn);
            }
            let refs = format!("{} → {}", s.head.name, s.base.name);
            ui.add(
                egui::Label::new(RichText::new(&refs).monospace().small().color(t.ink_soft))
                    .truncate(),
            )
            .on_hover_text(&refs);
            if let Some(u) = s.url.as_deref().or(facts.url.as_deref()) {
                ui.hyperlink_to("Ouvrir sur GitHub", u);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if acts.ready {
                cx.action_button(
                    ui,
                    &format!("pr-ready:{key}"),
                    "Prêt pour revue",
                    &pr_path("ready"),
                    Some(json!({"repo": repo, "number": number, "draft": false})),
                    Some("PR prête pour revue"),
                );
            }
            if acts.update_branch {
                cx.action_button(
                    ui,
                    &format!("update-branch:{key}"),
                    "Mettre à jour la branche",
                    &pr_path("update-branch"),
                    Some(base(repo, number)),
                    Some("Branche mise à jour"),
                );
            }
            if cx.action_button(
                ui,
                &format!("pr-refresh:{key}"),
                "Rafraîchir",
                &pr_path("refresh"),
                None,
                None,
            ) {
                cx.invalidate("prs");
            }
            if refreshing {
                ui::muted(ui, "…");
            }
        });
        ui.add_space(4.0);
        merge_block(ui, cx, key, flow, s, repo, number);
    });
}

fn merge_block(
    ui: &mut Ui,
    cx: &mut Cx,
    key: &str,
    flow: Option<&IssueFlow>,
    s: &PrStatus,
    repo: &str,
    number: u64,
) {
    let target = format!("PR #{number} → {}", s.base.name);
    match merge_route(flow, s) {
        MergeRoute::Flow(step) => {
            let id = format!("pr-merge-step:{key}");
            merge_title(ui, &target);
            if ui::confirm_button(ui, &id, "Merger", Tone::Ok) {
                cx.post(
                    &id,
                    &format!("/flows/{}/steps/{}/approve", enc(key), enc(&step)),
                    None,
                    Some("Merge approuvé"),
                );
            }
            ui::muted(
                ui,
                &format!("Validation humaine : passe par l'étape « {step} » du flow."),
            );
        }
        MergeRoute::Direct => match s.head.sha.as_deref().filter(|h| !h.is_empty()) {
            Some(sha) => {
                let id = format!("pr-merge:{key}");
                merge_title(ui, &target);
                if ui::confirm_button(ui, &id, "Merger", Tone::Ok) {
                    cx.post(
                        &id,
                        &pr_path("merge"),
                        Some(json!({"repo": repo, "number": number, "expectedHeadSha": sha})),
                        Some("PR mergée"),
                    );
                }
                ui::muted(
                    ui,
                    &format!(
                        "Validation humaine : squash de {target}, branche distante supprimée."
                    ),
                );
            }
            None => ui::muted(ui, "Merge impossible : SHA de tête inconnu."),
        },
        MergeRoute::Blocked(why) => ui::muted(ui, &why),
    }
    let id = [format!("pr-merge:{key}"), format!("pr-merge-step:{key}")];
    for i in id {
        if let ActionState::Failed(e) = cx.action_state(&i) {
            ui.colored_label(Tone::Danger.color(), e.to_string());
        }
    }
}

fn merge_title(ui: &mut Ui, target: &str) {
    ui.label(RichText::new("Approuver le merge").family(theme::bold_family()));
    ui::muted(ui, target);
}

fn check_tone(k: CheckKind) -> Tone {
    match k {
        CheckKind::Pass => Tone::Ok,
        CheckKind::Fail => Tone::Danger,
        CheckKind::Pending => Tone::Warn,
        CheckKind::Neutral => Tone::Muted,
    }
}

fn checks(ui: &mut Ui, cx: &mut Cx, s: &PrStatus, repo: &str, number: u64, can_fix: bool) {
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        let (sum, tone) = check_summary(&s.checks.runs, &s.checks.verdict);
        ui.horizontal_wrapped(|ui| {
            ui::section_title(ui, "Checks");
            ui::pill(ui, &sum, tone);
        });
        for r in &s.checks.runs {
            let k = check_kind(r);
            ui.horizontal_wrapped(|ui| {
                ui::dot(ui, check_tone(k));
                ui.label(&r.name);
                ui.label(
                    RichText::new(
                        r.conclusion
                            .as_deref()
                            .filter(|c| !c.is_empty())
                            .unwrap_or(&r.status)
                            .to_lowercase(),
                    )
                    .monospace()
                    .size(theme::SIZE_LABEL)
                    .color(theme::get().ink_muted),
                );
                if let Some(u) = r.url.as_deref().filter(|u| !u.is_empty()) {
                    ui.hyperlink_to("détails", u);
                }
                if k == CheckKind::Fail && can_fix {
                    cx.action_button(
                        ui,
                        &format!("pr-fix-check:{repo}#{number}:{}", r.name),
                        "Renvoyer à l'agent",
                        &pr_path("fix"),
                        Some(fix_body(repo, number, &[], &[], &check_note(r, ""))),
                        Some("Session de correction lancée"),
                    );
                }
            });
        }
        let blocking: Vec<_> = s.gate.items.iter().filter(|i| !i.ok).collect();
        if !blocking.is_empty() && s.state == "open" {
            ui.add_space(4.0);
            ui::muted(ui, "Porte de merge :");
            for i in blocking {
                ui.label(
                    RichText::new(format!("• {}", gate_label(&i.id)))
                        .small()
                        .color(Tone::Warn.color()),
                );
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn conversation(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    d: &PrDetail,
    repo: &str,
    number: u64,
    acts: &PrActions,
) {
    let unresolved = unresolved_count(&d.threads);
    ui.horizontal_wrapped(|ui| {
        ui::section_title(ui, "Conversation");
        ui::pill(
            ui,
            &format!(
                "{unresolved} fil{} non résolu{}",
                plural(unresolved),
                plural(unresolved)
            ),
            if unresolved > 0 { Tone::Warn } else { Tone::Ok },
        );
    });
    for i in ordered_threads(&d.threads) {
        thread_card(
            ui,
            cx,
            st,
            md,
            &d.threads[i],
            repo,
            number,
            acts,
            &d.status.viewer,
        );
    }
    let mut items: Vec<(&str, Item)> = d
        .comments
        .iter()
        .map(|c| (c.created_at.as_str(), Item::Comment(c)))
        .chain(
            d.reviews
                .iter()
                .filter(|r| !comment_body(&r.points).trim().is_empty())
                .map(|r| (r.submitted_at.as_str(), Item::Review(r))),
        )
        .collect();
    items.sort_by(|a, b| a.0.cmp(b.0));
    for (_, it) in items {
        match it {
            Item::Comment(c) => {
                comment_card(ui, cx, st, md, c, repo, number, acts, &d.status.viewer)
            }
            Item::Review(r) => {
                ui::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&r.author).family(theme::bold_family()));
                        ui::pill(ui, &r.state.to_lowercase(), Tone::Muted);
                        ui::muted(ui, &datetime_iso(Some(&r.submitted_at)));
                    });
                    markdown(ui, md, &comment_body(&r.points));
                });
            }
        }
    }
    if acts.comment {
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::multiline(&mut st.new_comment)
                .hint_text("Ajouter un commentaire (Markdown)…")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        let body = json!({"repo": repo, "number": number, "body": st.new_comment});
        let (mut text, mut sent) = (
            std::mem::take(&mut st.new_comment),
            std::mem::take(&mut st.sent),
        );
        submit(
            ui,
            cx,
            &mut sent,
            &format!("pr-comment:{repo}#{number}"),
            "Commenter",
            &mut text,
            &pr_path("comments"),
            body,
            "Commentaire ajouté",
        );
        st.new_comment = text;
        st.sent = sent;
    }
}

enum Item<'a> {
    Comment(&'a PrComment),
    Review(&'a crate::api::types::pr::PrReviewEntry),
}

fn plural(n: usize) -> &'static str {
    if n > 1 {
        "s"
    } else {
        ""
    }
}

#[allow(clippy::too_many_arguments)]
fn thread_card(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    th: &PrThread,
    repo: &str,
    number: u64,
    acts: &PrActions,
    _viewer: &str,
) {
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if acts.fix && !th.is_resolved {
                let mut on = st.sel_threads.contains(&th.thread_id);
                if ui.checkbox(&mut on, "").changed() {
                    if on {
                        st.sel_threads.insert(th.thread_id.clone());
                    } else {
                        st.sel_threads.remove(&th.thread_id);
                    }
                }
            }
            let place = match (&th.path, th.line) {
                (Some(p), Some(l)) => format!("{p}:{l}"),
                (Some(p), None) => p.clone(),
                _ => "Fil général".into(),
            };
            ui.add(
                egui::Label::new(RichText::new(&place).monospace().small().color(t.ink_soft))
                    .truncate(),
            )
            .on_hover_text(&place);
            if th.is_resolved {
                ui::pill(ui, "Résolu", Tone::Ok);
            }
            if th.is_outdated {
                ui::pill(ui, "Obsolète", Tone::Muted);
            }
        });
        if let Some(h) = th
            .comments
            .first()
            .and_then(|c| c.diff_hunk.as_deref())
            .filter(|h| !h.is_empty())
        {
            egui::CollapsingHeader::new(RichText::new("Extrait du diff").small())
                .id_salt(("hunk", &th.thread_id))
                .show(ui, |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt(("hunk-x", &th.thread_id))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(h).monospace().small().color(t.ink_soft),
                                )
                                .extend(),
                            );
                        });
                });
        }
        for (i, c) in th.comments.iter().enumerate() {
            ui.separator();
            thread_comment(ui, cx, st, md, c, &th.thread_id, i, repo, number);
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if acts.comment {
                let mut text = std::mem::take(st.replies.entry(th.thread_id.clone()).or_default());
                ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text("Répondre…")
                        .desired_width(ui.available_width().min(360.0)),
                );
                let id = format!("pr-reply:{}", th.thread_id);
                let body =
                    json!({"repo": repo, "number": number, "threadId": th.thread_id, "body": text});
                let mut sent = std::mem::take(&mut st.sent);
                submit(
                    ui,
                    cx,
                    &mut sent,
                    &id,
                    "Répondre",
                    &mut text,
                    &pr_path("threads/reply"),
                    body,
                    "Réponse envoyée",
                );
                st.sent = sent;
                st.replies.insert(th.thread_id.clone(), text);
            }
            if acts.comment {
                cx.action_button(
                    ui,
                    &format!("pr-resolve:{}", th.thread_id),
                    if th.is_resolved {
                        "Rouvrir"
                    } else {
                        "Résoudre"
                    },
                    &pr_path("threads/resolve"),
                    Some(json!({
                        "repo": repo, "number": number,
                        "threadIds": [th.thread_id], "unresolve": th.is_resolved
                    })),
                    None,
                );
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn thread_comment(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    c: &ThreadComment,
    thread_id: &str,
    i: usize,
    repo: &str,
    number: u64,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&c.author).family(theme::bold_family()));
        ui::muted(ui, &datetime_iso(Some(&c.created_at)));
        if let (true, Some(id)) = (c.is_mine, c.database_id) {
            own_controls(
                ui,
                cx,
                st,
                &format!("r:{id}"),
                &c.body,
                &format!("/prs/review-comments/{id}"),
                repo,
                number,
                &format!("{thread_id}:{i}"),
            );
        }
    });
    edit_or_view(
        ui,
        st,
        md,
        &format!("r:{}", c.database_id.unwrap_or(0)),
        &c.body,
        c.is_mine,
    );
}

#[allow(clippy::too_many_arguments)]
fn comment_card(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    c: &PrComment,
    repo: &str,
    number: u64,
    acts: &PrActions,
    viewer: &str,
) {
    let body = comment_body(&c.points);
    let mine = is_mine(c, viewer);
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if acts.fix && !c.points.is_empty() {
                let mut on = c.points.iter().all(|p| st.sel_points.contains(&p.id));
                if ui.checkbox(&mut on, "").changed() {
                    for p in &c.points {
                        if on {
                            st.sel_points.insert(p.id.clone());
                        } else {
                            st.sel_points.remove(&p.id);
                        }
                    }
                }
            }
            ui.label(RichText::new(&c.author).family(theme::bold_family()));
            if c.bot {
                ui::pill(ui, "bot", Tone::Muted);
            }
            ui::muted(ui, &datetime_iso(Some(&c.created_at)));
            if mine {
                own_controls(
                    ui,
                    cx,
                    st,
                    &format!("c:{}", c.id),
                    &body,
                    &format!("/prs/comments/{}", c.id),
                    repo,
                    number,
                    &c.id.to_string(),
                );
            }
        });
        edit_or_view(ui, st, md, &format!("c:{}", c.id), &body, mine);
    });
}

#[allow(clippy::too_many_arguments)]
fn own_controls(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    edit_key: &str,
    body: &str,
    path: &str,
    repo: &str,
    number: u64,
    uid: &str,
) {
    if ui.small_button("Modifier").clicked() {
        st.editing = Some((edit_key.to_string(), body.to_string()));
    }
    let id = format!("pr-del:{uid}");
    if ui::confirm_button(ui, &id, "Supprimer", Tone::Danger) {
        cx.delete(
            &id,
            path,
            Some(base(repo, number)),
            Some("Commentaire supprimé"),
        );
    }
    if let Some(text) = st
        .editing
        .clone()
        .filter(|(k, _)| k == edit_key)
        .map(|(_, t)| t)
    {
        let eid = format!("pr-edit:{uid}");
        if ui.small_button("Enregistrer").clicked() {
            cx.patch(
                &eid,
                path,
                Some(json!({"repo": repo, "number": number, "body": text})),
                Some("Commentaire modifié"),
            );
            st.editing = None;
        }
        if ui.small_button("Annuler").clicked() {
            st.editing = None;
        }
    }
}

fn edit_or_view(
    ui: &mut Ui,
    st: &mut PrTabState,
    md: &mut CommonMarkCache,
    edit_key: &str,
    body: &str,
    mine: bool,
) {
    match st.editing.as_mut().filter(|(k, _)| mine && k == edit_key) {
        Some((_, text)) => {
            ui.add(
                egui::TextEdit::multiline(text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        }
        None => markdown(ui, md, body),
    }
}

fn fix_panel(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut PrTabState,
    repo: &str,
    number: u64,
    acts: &PrActions,
) {
    ui::section_title(ui, "Renvoyer à l'agent");
    let id = format!("pr-fix:{repo}#{number}");
    if let Some(v) = cx.actions.take_result(&id) {
        st.fix_session = v
            .get("session_id")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    if !acts.fix {
        ui::muted(ui, "Réservé aux PR ouvertes dont vous êtes l'auteur.");
    } else {
        ui::muted(
            ui,
            "Cochez des fils non résolus ou des commentaires, puis lancez une session de correction.",
        );
        ui.add(
            egui::TextEdit::multiline(&mut st.note)
                .hint_text("Consigne pour l'agent (facultatif)")
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        let (nt, np) = (st.sel_threads.len(), st.sel_points.len());
        let threads: Vec<String> = st.sel_threads.iter().cloned().collect();
        let points: Vec<String> = st.sel_points.iter().cloned().collect();
        ui.horizontal(|ui| {
            let ready = nt + np > 0;
            let pending = cx.action_state(&id) == ActionState::Pending;
            if ui
                .add_enabled(
                    ready && !pending,
                    egui::Button::new(format!(
                        "Renvoyer à l'agent ({nt} fil{}, {np} point{})",
                        plural(nt),
                        plural(np)
                    )),
                )
                .clicked()
            {
                cx.post(
                    &id,
                    &pr_path("fix"),
                    Some(fix_body(repo, number, &threads, &points, &st.note)),
                    Some("Session de correction lancée"),
                );
                st.sel_threads.clear();
                st.sel_points.clear();
            }
            if pending {
                ui::muted(ui, "…");
            }
        });
        if let ActionState::Failed(e) = cx.action_state(&id) {
            ui.colored_label(Tone::Danger.color(), e.to_string());
        }
    }
    fix_session_row(ui, cx, repo, number, st.fix_session.as_deref());
}

pub(super) fn fix_session_row(
    ui: &mut Ui,
    cx: &mut Cx,
    repo: &str,
    number: u64,
    fallback: Option<&str>,
) {
    let live = latest_fix(cx.realtime.recent.iter(), repo, number);
    let sess = live
        .as_ref()
        .map(|f| f.session_id.clone())
        .or_else(|| fallback.map(str::to_string));
    if let Some(sid) = sess {
        ui.horizontal_wrapped(|ui| {
            let (txt, tone) = match &live {
                Some(f) if f.error.is_some() => ("échec", Tone::Danger),
                Some(f) if f.ended && f.reply_check == "unanswered" => {
                    ("terminée, fils sans réponse", Tone::Warn)
                }
                Some(f) if f.ended => ("terminée", Tone::Ok),
                _ => ("en cours", Tone::Warn),
            };
            ui.label(format!(
                "Session de correction {}",
                sid.chars().take(8).collect::<String>()
            ));
            ui::pill(ui, txt, tone);
            if ui.small_button("Voir dans Agents").clicked() {
                cx.go(Route::Agents);
            }
        });
    }
}
