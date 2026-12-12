//! Collapsible right panel of a session: git context, activity, images and changed files.
use super::model::Node;
use super::net::{SessionActivity, SessionChanges, SessionGit};
use super::pics::Pics;
use super::style::View;
use super::{activity_lines, ci_chip, now_ms, pr_chip};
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
