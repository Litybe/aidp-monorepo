//! What the merge decision needs, in one screen: the result kept at the head of the PR (art, map) or its
//! code (per-file diff), then each acceptance criterion with its result.
use super::flow::{run_ids_of, step_of_runs, IconStatus};
use super::merge::*;
use super::tabs::{all_run_files, run_files_path};
use super::ticket::route_of;
use super::util::{enc, enc_path, status_dot};
use crate::api::types::issue::{IssueFlow, PrFileDiff, PrFileEntry, PrFilesPage, TicketPr};
use crate::api::types::Ticket;
use crate::cx::Cx;
use crate::store::State;
use crate::theme;
use crate::ui::{self, Tone};
use egui::{RichText, Ui};
use std::collections::HashMap;

use super::diff_logic::{clamp_diff_size, step_diff_size, DIFF_SIZE_DEFAULT};

const PREF_SIZE: &str = "pr/diff_size";

/// The current step when it is a merge gate (id contains "merge") waiting on a human.
pub fn pending_merge_step(flow: &IssueFlow) -> Option<&str> {
    let cur = flow.current.as_deref()?;
    (cur.contains("merge")
        && flow
            .steps
            .get(cur)
            .is_some_and(|s| s.status == "waiting_human"))
    .then_some(cur)
}

/// The ticket waits for the merge decision.
pub fn is_merge_pending(flow: &IssueFlow) -> bool {
    pending_merge_step(flow).is_some()
}

#[derive(Default)]
pub struct MergeState {
    pub open: HashMap<String, bool>,
    pub all_files: bool,
    pub all_images: bool,
    pub viewed: HashMap<String, bool>,
    pub review: super::diff_view::ReviewState,
    /// File whose card the page must scroll to (navigator click).
    scroll_to: Option<String>,
    /// Directory grouping of the file list, keyed by a hash of the names.
    nav: Option<NavGroups>,
}

/// Hash of the file names plus the directory grouping built from them.
type NavGroups = (u64, Vec<(String, Vec<usize>)>);

fn criterion_icon(s: CriterionStatus) -> IconStatus {
    match s {
        CriterionStatus::Pass => IconStatus::Success,
        CriterionStatus::Fail => IconStatus::Failure,
        CriterionStatus::Deferred => IconStatus::Human,
        CriterionStatus::Unverified => IconStatus::Skipped,
    }
}

/// « 5 réussis · 1 reporté · 0 échoué · 2 non vérifiés » strip.
fn criteria_summary(ui: &mut Ui, rows: &[CriterionRow]) {
    if rows.is_empty() {
        return ui::muted(ui, "Aucun critère d'acceptation trouvé dans l'issue.");
    }
    let counts = count_statuses(rows);
    let order = [
        CriterionStatus::Pass,
        CriterionStatus::Fail,
        CriterionStatus::Deferred,
        CriterionStatus::Unverified,
    ];
    ui.horizontal_wrapped(|ui| {
        for (i, s) in order.iter().enumerate() {
            let c = if counts[i] == 0 {
                theme::get().ink_faint
            } else {
                theme::get().ink
            };
            status_dot(ui, criterion_icon(*s));
            ui.label(RichText::new(format!("{} {}", counts[i], s.label())).color(c));
        }
    });
}

fn criteria_table(ui: &mut Ui, rows: &[CriterionRow]) {
    if rows.is_empty() {
        return ui::muted(ui, "Aucun critère d'acceptation trouvé dans l'issue.");
    }
    let t = theme::get();
    egui::ScrollArea::horizontal()
        .scroll_bar_visibility(super::util::hbar(ui))
        .id_salt("criteria_scroll")
        .show(ui, |ui| {
            egui::Grid::new("criteria")
                .striped(true)
                .num_columns(4)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    for h in ["Critère", "Libellé", "Résultat", "Preuve"] {
                        ui.label(
                            RichText::new(h.to_uppercase())
                                .small()
                                .family(crate::theme::bold_family())
                                .color(t.ink_faint),
                        );
                    }
                    ui.end_row();
                    for r in rows {
                        let id = RichText::new(&r.id).monospace().strong();
                        ui.label(if r.status == CriterionStatus::Fail {
                            id.color(t.failure)
                        } else {
                            id
                        });
                        ui.scope(|ui| {
                            ui.set_max_width(320.0);
                            if !r.label.is_empty() {
                                ui.label(RichText::new(&r.label).color(t.ink_soft));
                            } else if !r.listed {
                                ui::muted(ui, "Vérification des stages, absente de l'issue.");
                            }
                        });
                        ui.horizontal(|ui| {
                            status_dot(ui, criterion_icon(r.status));
                            ui.label(r.status.label());
                        });
                        ui.scope(|ui| {
                            ui.set_max_width(380.0);
                            proof(ui, r);
                        });
                        ui.end_row();
                    }
                });
        });
}

fn proof(ui: &mut Ui, r: &CriterionRow) {
    let t = theme::get();
    if r.proof.is_empty() && r.status == CriterionStatus::Unverified {
        return ui::muted(ui, "Aucun résultat trouvé dans les stages.");
    }
    const PREVIEW: usize = 160;
    if r.proof.chars().count() > PREVIEW {
        egui::CollapsingHeader::new(format!(
            "{}…",
            super::util::clip_chars(&r.proof, PREVIEW).trim_end_matches('…')
        ))
        .id_salt(("proof", &r.id))
        .show(ui, |ui| {
            ui.label(&r.proof);
        });
    } else if !r.proof.is_empty() {
        ui.label(RichText::new(&r.proof).color(t.ink_soft));
    }
    if !r.source.is_empty() {
        let raw = if r.status == CriterionStatus::Unverified && !r.raw.is_empty() {
            format!(" · statut brut « {} »", r.raw)
        } else {
            String::new()
        };
        ui.label(
            RichText::new(format!("{}{raw}", r.source))
                .small()
                .color(t.ink_faint),
        );
    }
}

/// Criterion results of the whole flow, read from every `findings` / `review` / `playtest` JSON of its runs.
fn criteria_results(
    cx: &mut Cx,
    flow: &IssueFlow,
) -> (HashMap<String, CriterionResult>, usize, bool) {
    let mut ids = run_ids_of(flow);
    ids.sort();
    let listing = all_run_files(cx, &ids);
    let steps = step_of_runs(flow);
    let mut wanted: Vec<_> = listing
        .files
        .iter()
        .filter(|f| f.1.kind == "json" && is_result_file(&f.1.path))
        .collect();
    wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.path.cmp(&b.1.path)));
    let (mut ordered, mut sources, mut pending) = (vec![], 0, listing.pending);
    for (run, f) in wanted {
        let path = run_files_path(run, &f.path);
        let q = cx
            .store
            .get_with::<String>(&format!("merge/json/{run}/{}", f.path), move |c| {
                c.get_text(&path)
            });
        pending |= q.data.is_none() && q.state == State::Loading;
        let Some(text) = q.data else { continue };
        let source = format!(
            "{} · {}",
            steps.get(run.as_str()).copied().unwrap_or("run"),
            f.path
        );
        let found = results_from_json(&parse_json_text(&text), &source);
        sources += usize::from(!found.is_empty());
        ordered.extend(found);
    }
    (fold_results(ordered), sources, pending)
}

fn section(ui: &mut Ui, title: &str, hint: Option<String>, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(title)
                .family(crate::theme::bold_family())
                .size(16.0),
        );
        if let Some(h) = hint {
            ui.label(RichText::new(h).small().color(theme::get().ink_faint));
        }
    });
    add(ui);
    ui.add_space(theme::GAP);
}

#[allow(clippy::too_many_arguments)]
pub fn merge_overview(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut MergeState,
    ticket: &Ticket,
    flow: &IssueFlow,
    body: &str,
    ticket_pr: Option<&TicketPr>,
    pr_loading: bool,
) {
    let route = route_of(ticket);
    let visual = route.visual();
    let repo = ticket_pr
        .and_then(|p| p.repo.clone())
        .or_else(|| flow.pr.as_ref().and_then(|p| p.repository.clone()))
        .filter(|r| !r.is_empty());
    let number = ticket_pr
        .and_then(|p| p.number)
        .or_else(|| flow.pr.as_ref().map(|p| p.number))
        .filter(|n| *n > 0);
    let sha = ticket_pr
        .and_then(|p| p.head.as_ref())
        .and_then(|h| h.sha.clone())
        .filter(|s| !s.is_empty());
    let (results, sources, pending) = criteria_results(cx, flow);
    let rows = build_rows(&parse_criteria(body), &results);
    let t = theme::get();

    ui::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(route.label())
                    .family(crate::theme::bold_family())
                    .color(t.ink_soft),
            );
            criteria_summary(ui, &rows);
        });
    });
    ui.add_space(theme::GAP);

    let hint = sha
        .as_ref()
        .map(|s| format!("tête de la PR {}", s.chars().take(7).collect::<String>()));
    section(
        ui,
        if visual { "Résultat final" } else { "Code" },
        hint,
        |ui| {
            let (Some(repo), Some(number), Some(sha)) = (&repo, number, &sha) else {
                if pr_loading {
                    ui::muted(ui, "Chargement de la PR…");
                } else {
                    ui.colored_label(
                        Tone::Danger.color(),
                        "PR introuvable : le daemon n'a pas donné sa tête (dépôt, numéro, SHA).",
                    );
                }
                return;
            };
            let q = cx.get::<PrFilesPage>(
                &format!("merge/files/{repo}/{number}/{sha}"),
                &format!("/prs/files?repo={}&number={number}", enc(repo)),
            );
            match (&q.data, &q.error) {
                (Some(page), _) if visual => {
                    final_result(ui, cx, st, repo, sha, &page.files, &run_ids_of(flow))
                }
                (Some(page), _) => {
                    code_changes(ui, cx, st, &page.files, page.has_more, repo, number, sha)
                }
                (None, Some(e)) => {
                    ui.colored_label(
                        Tone::Danger.color(),
                        format!("Fichiers de la PR illisibles : {e}"),
                    );
                }
                _ => ui::muted(ui, "Chargement des fichiers de la PR…"),
            }
        },
    );

    let hint = if pending {
        "lecture des résultats…".to_string()
    } else if sources == 0 {
        "aucun résultat de stage trouvé".to_string()
    } else {
        format!(
            "{sources} fichier{} de résultats",
            super::util::plural(sources)
        )
    };
    section(ui, "Critères d'acceptation", Some(hint), |ui| {
        criteria_table(ui, &rows)
    });
}

/// Files of the PR tab: the same list and diffs as the merge overview.
pub fn files_section(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut MergeState,
    repo: &str,
    number: u64,
    sha: &str,
) {
    let q = cx.get::<PrFilesPage>(
        &format!("merge/files/{repo}/{number}/{sha}"),
        &format!("/prs/files?repo={}&number={number}", enc(repo)),
    );
    match (&q.data, &q.error) {
        (Some(page), _) => {
            code_changes(ui, cx, st, &page.files, page.has_more, repo, number, sha);
            super::diff_view::batch_bar(ui, cx, &mut st.review, repo, number);
        }
        (None, Some(e)) => {
            ui.colored_label(
                Tone::Danger.color(),
                format!("Fichiers de la PR illisibles : {e}"),
            );
        }
        _ => ui::muted(ui, "Chargement des fichiers de la PR…"),
    }
}

// ---------- code ----------

#[allow(clippy::too_many_arguments)]
fn code_changes(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut MergeState,
    files: &[PrFileEntry],
    has_more: bool,
    repo: &str,
    number: u64,
    sha: &str,
) {
    st.review.bind(cx, repo, number);
    if files.is_empty() {
        return ui::muted(ui, "La PR ne change aucun fichier.");
    }
    let t = theme::get();
    let (add, del): (u64, u64) = files
        .iter()
        .fold((0, 0), |a, f| (a.0 + f.additions, a.1 + f.deletions));
    let opens = initial_open(
        &files
            .iter()
            .map(|f| (f.additions, f.deletions))
            .collect::<Vec<_>>(),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "{}{} fichier{} ·",
            files.len(),
            if has_more { "+" } else { "" },
            super::util::plural(files.len())
        ));
        ui.label(
            RichText::new(format!("+{add}"))
                .monospace()
                .color(t.success),
        );
        ui.label(
            RichText::new(format!("−{del}"))
                .monospace()
                .color(t.failure),
        );
        if has_more {
            ui::muted(ui, "(les 100 premiers fichiers de la PR)");
        }
    });
    let shown = if st.all_files {
        files.len()
    } else {
        files.len().min(FILE_CAP)
    };
    if st.review.size == 0.0 {
        st.review.size = clamp_diff_size(cx.prefs().parse(PREF_SIZE).unwrap_or(DIFF_SIZE_DEFAULT));
    }
    ui.horizontal(|ui| {
        ui::muted(ui, "Taille du texte");
        if ui.small_button("A-").clicked() {
            st.review.size = step_diff_size(st.review.size, -1.0);
        }
        ui.label(format!("{}", st.review.size));
        if ui.small_button("A+").clicked() {
            st.review.size = step_diff_size(st.review.size, 1.0);
        }
    });
    if st
        .scroll_to
        .as_ref()
        .is_some_and(|t| !files.iter().any(|f| &f.filename == t))
    {
        st.scroll_to = None;
    }
    navigator(ui, st, files, shown);
    for (i, f) in files.iter().take(shown).enumerate() {
        file_card(
            ui,
            cx,
            st,
            f,
            opens.get(i).copied().unwrap_or(false),
            repo,
            number,
            sha,
        );
    }
    let sz = clamp_diff_size(st.review.size);
    cx.prefs().set(PREF_SIZE, &sz.to_string());
    if files.len() > shown
        && ui
            .button(format!(
                "Afficher les {} autres fichiers",
                files.len() - shown
            ))
            .clicked()
    {
        st.all_files = true;
    }
    st.review.flush(cx);
}

/// Changed files by directory (status, +/-); a click opens the file and scrolls to its card.
fn navigator(ui: &mut Ui, st: &mut MergeState, files: &[PrFileEntry], shown: usize) {
    let t = theme::get();
    let key = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        files.iter().for_each(|f| f.filename.hash(&mut h));
        h.finish()
    };
    if st.nav.as_ref().is_none_or(|(k, _)| *k != key) {
        let names: Vec<&str> = files.iter().map(|f| f.filename.as_str()).collect();
        st.nav = Some((key, group_by_dir(&names)));
    }
    let (_, groups) = st.nav.take().unwrap_or_default();
    egui::CollapsingHeader::new(format!("Fichiers modifiés ({})", files.len()))
        .id_salt("pr-nav")
        .default_open(files.len() <= 15)
        .show(ui, |ui| {
            for (dir, idx) in &groups {
                let dir = if dir.is_empty() { "(racine)" } else { dir };
                ui.label(
                    RichText::new(dir)
                        .monospace()
                        .size(theme::SIZE_BODY)
                        .color(t.ink_muted),
                );
                for &i in idx {
                    let f = &files[i];
                    let base = f.filename.rsplit('/').next().unwrap_or(&f.filename);
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        // Right-side items first so the truncated title only gets the remaining space.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("−{}", f.deletions))
                                    .monospace()
                                    .size(theme::SIZE_BODY)
                                    .color(t.failure),
                            );
                            ui.label(
                                RichText::new(format!("+{}", f.additions))
                                    .monospace()
                                    .size(theme::SIZE_BODY)
                                    .color(t.success),
                            );
                            ui::muted(ui, status_word(&f.status));
                            ui.horizontal_wrapped(|ui| {
                                let b = egui::Button::new(
                                    RichText::new(base).monospace().size(theme::SIZE_BODY),
                                )
                                .frame(false)
                                .truncate();
                                if ui.add(b).on_hover_text(&f.filename).clicked() {
                                    st.open.insert(format!("file:{}", f.filename), true);
                                    st.scroll_to = Some(f.filename.clone());
                                    if i >= shown {
                                        st.all_files = true;
                                    }
                                }
                            });
                        });
                    });
                }
            }
        });
    st.nav = Some((key, groups));
}

#[allow(clippy::too_many_arguments)]
fn file_card(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut MergeState,
    f: &PrFileEntry,
    default_open: bool,
    repo: &str,
    number: u64,
    sha: &str,
) {
    let t = theme::get();
    let key = format!("file:{}", f.filename);
    let open = st.open.get(&key).copied().unwrap_or(default_open);
    let changed = f.additions + f.deletions;
    let binary = is_binary_path(&f.filename);
    let missing = f.patch.is_none() && !binary && changed > 0;
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width());
        if st.scroll_to.as_deref() == Some(f.filename.as_str()) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
            st.scroll_to = None;
        }
        ui.horizontal(|ui| {
            if let Some(blob) = f.sha.as_deref() {
                let mut on = st.viewed.get(&f.filename).copied().unwrap_or(f.viewed);
                if ui.checkbox(&mut on, "").on_hover_text("Vu").changed() {
                    st.viewed.insert(f.filename.clone(), on);
                    cx.post(
                        &format!("viewed:{}", f.filename),
                        "/prs/viewed",
                        Some(serde_json::json!({
                            "repo": repo, "number": number, "path": f.filename,
                            "blobSha": blob, "viewed": on
                        })),
                        None,
                    );
                }
            }
            let title = RichText::new(format!("{} {}", if open { "v" } else { ">" }, f.filename))
                .monospace()
                .size(theme::SIZE_BODY);
            // Right-side items first so the truncated title only gets the remaining space.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("−{}", f.deletions))
                        .monospace()
                        .size(theme::SIZE_BODY)
                        .color(t.failure),
                );
                ui.label(
                    RichText::new(format!("+{}", f.additions))
                        .monospace()
                        .size(theme::SIZE_BODY)
                        .color(t.success),
                );
                ui::muted(ui, status_word(&f.status));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(egui::Button::new(title).frame(false).truncate())
                        .on_hover_text(&f.filename)
                        .clicked()
                    {
                        st.open.insert(key.clone(), !open);
                    }
                });
            });
        });
        if let Some(p) = &f.previous_filename {
            ui.label(
                RichText::new(format!("depuis {p}"))
                    .monospace()
                    .size(theme::SIZE_BODY)
                    .color(t.ink_faint),
            );
        }
        if !open {
            return;
        }
        ui.separator();
        let fetched = if missing {
            let q = cx.get::<PrFileDiff>(
                &format!("merge/diff/{repo}/{number}/{sha}/{}", f.filename),
                &format!(
                    "/prs/file-diff?repo={}&number={number}&path={}",
                    enc(repo),
                    enc(&f.filename)
                ),
            );
            if let (None, Some(e)) = (&q.data, &q.error) {
                ui.colored_label(Tone::Danger.color(), format!("Diff illisible : {e}"));
            }
            q.data
        } else {
            None
        };
        match f
            .patch
            .as_deref()
            .or_else(|| fetched.as_ref().map(|d| d.diff.as_str()))
        {
            Some(p) if !p.is_empty() => diff_body(ui, st, &f.filename, p),
            _ if binary || changed == 0 => ui::muted(ui, "Fichier binaire ou sans diff texte."),
            _ if missing && fetched.is_none() => ui::muted(ui, "Chargement du diff…"),
            _ => {}
        }
    });
}

fn diff_body(ui: &mut Ui, st: &mut MergeState, name: &str, patch: &str) {
    let detail = st.review.detail.clone();
    let threads = detail.as_ref().map_or(&[][..], |d| d.threads.as_slice());
    super::diff_view::show(ui, &mut st.review, name, patch, threads);
}

// ---------- visual result ----------

/// The file as it is at a commit of the repository, through the daemon (the repository is private).
pub fn head_file_path(repo: &str, sha: &str, path: &str) -> String {
    let raw = format!(
        "https://raw.githubusercontent.com/{repo}/{sha}/{}",
        enc_path(path)
    );
    format!("/github/asset?url={}", enc(&raw))
}

fn result_image(ui: &mut Ui, cx: &mut Cx, src: &str, path: &str, note: &str) {
    let t = theme::get();
    ui::card(ui, |ui| {
        ui.set_width(ui.available_width().min(520.0));
        match cx.images.get(src) {
            Some(tex) => {
                let size = tex.size_vec2();
                let scale = zoom_for(size.x, size.y, 480.0, 360.0);
                let avail = (ui.available_width() - 16.0).max(1.0);
                let fit = |v: egui::Vec2| v * (avail / v.x).min(1.0);
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(71, 85, 105))
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                            tex.id(),
                            fit(size * scale),
                        )));
                    });
                ui.label(RichText::new(path).monospace().small().color(t.ink_soft));
                ui::muted(
                    ui,
                    &format!(
                        "{} × {} px · zoom ×{scale}{}",
                        size.x,
                        size.y,
                        if note.is_empty() {
                            String::new()
                        } else {
                            format!(" · {note}")
                        }
                    ),
                );
                ui::muted(ui, "Taille réelle (1×)");
                ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                    tex.id(),
                    fit(size),
                )));
            }
            None if cx.images.failed(src) => ui::muted(ui, &format!("Image illisible : {path}")),
            None => ui::muted(ui, "Chargement…"),
        }
    });
}

fn final_result(
    ui: &mut Ui,
    cx: &mut Cx,
    st: &mut MergeState,
    repo: &str,
    sha: &str,
    files: &[PrFileEntry],
    run_ids: &[String],
) {
    let images: Vec<_> = files
        .iter()
        .filter(|f| is_image_path(&f.filename) && f.status != "removed")
        .collect();
    if images.is_empty() {
        return stale_result(ui, cx, run_ids);
    }
    let shown = if st.all_images {
        images.len()
    } else {
        images.len().min(IMAGE_CAP)
    };
    ui.horizontal_wrapped(|ui| {
        for f in images.iter().take(shown) {
            result_image(
                ui,
                cx,
                &head_file_path(repo, sha, &f.filename),
                &f.filename,
                status_word(&f.status),
            );
        }
    });
    if images.len() > shown
        && ui
            .button(format!(
                "Afficher les {} autres images",
                images.len() - shown
            ))
            .clicked()
    {
        st.all_images = true;
    }
}

/// The PR has no image: the runs' renders, flagged as possibly out of date.
fn stale_result(ui: &mut Ui, cx: &mut Cx, run_ids: &[String]) {
    let rf = all_run_files(cx, run_ids);
    let imgs: Vec<_> = rf
        .files
        .iter()
        .filter(|f| f.1.kind == "png" || f.1.kind == "gif")
        .collect();
    let imgs = &imgs[imgs.len().saturating_sub(IMAGE_CAP)..];
    if imgs.is_empty() {
        return ui::muted(
            ui,
            if rf.pending {
                "Chargement…"
            } else {
                "Aucune image dans les runs non plus."
            },
        );
    }
    ui.colored_label(
        Tone::Warn.color(),
        "Rendus des runs : ils peuvent être périmés, la PR ne contient pas d'image.",
    );
    ui.horizontal_wrapped(|ui| {
        for (run, f) in imgs {
            result_image(
                ui,
                cx,
                &run_files_path(run, &f.path),
                &f.path,
                "artefact de run",
            );
        }
    });
}
