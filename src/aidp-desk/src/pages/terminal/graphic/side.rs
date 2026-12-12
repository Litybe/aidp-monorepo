//! Collapsible right panel of a session: git context, activity, images and changed files.
use super::model::Node;
use super::net::{SessionActivity, SessionChanges, SessionGit};
use super::pics::Pics;
use super::style::View;
use super::{activity_lines, ci_chip, now_ms, pr_chip};
use crate::api::types::ContextUsage;
use crate::theme::conv;
use egui::{RichText, Ui};
use egui_phosphor::regular as ph;

/// Side panel width and the smallest available width that still shows it.
pub const WIDTH: f32 = 320.0;
pub const MIN_AVAIL: f32 = 1280.0;

/// Every image path of the feed (also under tool calls), first seen first.
pub fn images(nodes: &[Node]) -> Vec<String> {
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Image(p) => out.push(p.clone()),
                Node::Tool(t) => {
                    out.extend(t.images.iter().cloned());
                    walk(&t.children, out);
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(nodes, &mut out);
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// What the panel shows, borrowed from the session.
pub struct Data<'a> {
    pub git: Option<&'a SessionGit>,
    pub activity: &'a SessionActivity,
    pub changes: &'a SessionChanges,
    pub images: &'a [String],
    pub cwd: &'a str,
    pub context: Option<&'a ContextUsage>,
}

fn section(ui: &mut Ui, v: &View, title: &str, count: usize, add: impl FnOnce(&mut Ui)) {
    let head = RichText::new(if count > 0 {
        format!("{title}  {count}")
    } else {
        title.to_string()
    })
    .font(conv::font(conv::SANS_MEDIUM, 12.0))
    .color(v.dim);
    egui::CollapsingHeader::new(head)
        .id_salt(title)
        .default_open(true)
        .show(ui, add);
}

pub fn show(ui: &mut Ui, v: &View, pics: &mut Pics, d: &Data) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if let Some(c) = d.context.filter(|c| c.window > 0.0) {
                section(ui, v, "Contexte", 0, |ui| context_gauge(ui, c, None));
            }
            section(ui, v, "Git", 0, |ui| git(ui, v, d.git));
            let n = d.activity.total as usize;
            section(ui, v, "Activité", n, |ui| {
                let lines = activity_lines(d.activity, now_ms());
                if lines.is_empty() {
                    ui.label(v.dim("Rien en cours"));
                }
                for l in lines {
                    ui.label(v.dim(l));
                }
            });
            section(ui, v, "Images", d.images.len(), |ui| {
                if d.images.is_empty() {
                    ui.label(v.dim("Aucune image"));
                }
                ui.horizontal_wrapped(|ui| {
                    for p in d.images {
                        pics.thumb_sized(ui, p, 96.0);
                    }
                });
            });
            let files = &d.changes.files;
            section(ui, v, "Fichiers modifiés", files.len(), |ui| {
                if files.is_empty() {
                    ui.label(v.dim("Aucun fichier modifié"));
                }
                for f in files {
                    changed_file(ui, v, f, d.cwd);
                }
            });
        });
}

/// Context-window share from which the gauge turns amber, then red.
const CONTEXT_AMBER: f64 = 70.0;
const CONTEXT_RED: f64 = 90.0;

/// `31,8k`, `524k`, `1,2M`.
fn short_tokens(n: f64) -> String {
    if n >= 1e6 {
        format!("{}M", crate::format::number(n / 1e6, 1))
    } else if n >= 1e3 {
        format!("{}k", crate::format::number(n / 1e3, 1))
    } else {
        crate::format::number(n, 0)
    }
}

pub fn context_color(percent: f64) -> egui::Color32 {
    if percent >= CONTEXT_RED {
        conv::ERR
    } else if percent >= CONTEXT_AMBER {
        conv::ACCENT
    } else {
        conv::INK_MUTED
    }
}

/// `31,8k / 524k · 6 %`.
pub fn context_text(c: &ContextUsage) -> String {
    format!(
        "{} / {} · {} %",
        short_tokens(c.tokens),
        short_tokens(c.window),
        c.percent.round()
    )
}

/// Thin coloured bar + `tokens / fenêtre · %`, tooltip with compactions and model.
pub fn context_gauge(ui: &mut Ui, c: &ContextUsage, model: Option<&str>) {
    let color = context_color(c.percent);
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(48.0, 4.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 2.0, conv::INK_FAINT.gamma_multiply(0.3));
            let w = rect.width() * (c.percent / 100.0).clamp(0.0, 1.0) as f32;
            p.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(w, 4.0)),
                2.0,
                color,
            );
            ui.label(
                RichText::new(context_text(c))
                    .font(conv::font(conv::SANS, 11.0))
                    .color(color),
            );
        })
        .response;
    let mut tip = format!(
        "{} / {} jetons",
        crate::format::tokens(c.tokens),
        crate::format::tokens(c.window)
    );
    if c.compactions > 0 {
        tip.push_str(&format!("\n{} compactage(s)", c.compactions));
    }
    if let Some(m) = model {
        tip.push_str(&format!("\nModèle : {m}"));
    }
    r.on_hover_text(tip);
}

fn git(ui: &mut Ui, v: &View, g: Option<&SessionGit>) {
    let Some(g) = g.filter(|g| g.branch.is_some()) else {
        ui.label(v.dim("Pas de dépôt git"));
        return;
    };
    ui.horizontal_wrapped(|ui| {
        if let Some(b) = &g.branch {
            v.chip(ui, conv::INK_MUTED, &format!("{} {b}", ph::GIT_BRANCH));
        }
        if let Some(ci) = &g.ci {
            ci_chip(ui, v, ci);
        }
        if let Some(pr) = &g.pr {
            pr_chip(ui, v, pr);
        }
    });
    if g.is_worktree {
        if let Some(root) = &g.worktree_root {
            ui.label(v.dim(format!("{} {root}", ph::TREE_STRUCTURE)));
        }
    }
    if let Some(reason) = g.pr.as_ref().and_then(|p| p.blocked_reason.as_ref()) {
        ui.label(v.dim(format!("Bloquée : {reason}")));
    }
    if let Some(ci) = g.ci.as_ref().filter(|c| !c.failed.is_empty()) {
        ui.label(v.dim(format!("En échec : {}", ci.failed.join(", "))));
    }
}

fn changed_file(ui: &mut Ui, v: &View, f: &super::net::ChangedFile, cwd: &str) {
    let r = ui
        .horizontal(|ui| {
            let code = f.status.trim();
            ui.label(
                RichText::new(if code.is_empty() { "·" } else { code })
                    .font(conv::font(conv::MONO, 11.0))
                    .color(conv::INK_FAINT),
            );
            let name = f.path.rsplit(['/', '\\']).next().unwrap_or(&f.path);
            ui.add(egui::Label::new(v.txt(name)).truncate())
                .on_hover_text(&f.path);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(n) = f.deletions.filter(|n| *n > 0) {
                    ui.label(RichText::new(format!("−{n}")).color(conv::ERR).size(11.0));
                }
                if let Some(n) = f.insertions.filter(|n| *n > 0) {
                    ui.label(RichText::new(format!("+{n}")).color(conv::OK).size(11.0));
                }
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.clicked() {
        reveal(&std::path::Path::new(cwd).join(&f.path));
    }
}

/// Shows the file in the OS file manager (never runs it).
fn reveal(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let cmd = "open";
        #[cfg(not(target_os = "macos"))]
        let cmd = "xdg-open";
        if let Some(dir) = path.parent() {
            let _ = std::process::Command::new(cmd).arg(dir).spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_text_is_compact_and_tone_follows_the_fill() {
        let c = ContextUsage {
            tokens: 31_800.0,
            window: 524_000.0,
            percent: 6.07,
            compactions: 0,
        };
        assert_eq!(context_text(&c), "31,8k / 524k · 6 %");
        assert_eq!(context_color(69.9), conv::INK_MUTED);
        assert_eq!(context_color(70.0), conv::ACCENT);
        assert_eq!(context_color(90.0), conv::ERR);
    }

    #[test]
    fn images_are_collected_under_tools_and_deduplicated() {
        let t = super::super::model::ToolCard {
            images: vec!["a.png".into(), "b.png".into()],
            children: vec![Node::Image("c.png".into())],
            ..Default::default()
        };
        let nodes = vec![Node::Image("a.png".into()), Node::Tool(t)];
        assert_eq!(images(&nodes), ["a.png", "b.png", "c.png"]);
    }
}
