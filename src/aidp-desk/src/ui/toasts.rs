use super::Tone;
use crate::theme;
use std::time::{Duration, Instant};

const TOAST_TTL: Duration = Duration::from_secs(5);
const MAX_TOASTS: usize = 5;

struct Toast {
    id: u64,
    text: String,
    tone: Tone,
    until: Instant,
}

/// Discreet messages that leave by themselves after 5 s (one-shot repaint at expiry, no timer loop).
#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next: u64,
}

impl Toasts {
    pub fn push(&mut self, text: &str, tone: Tone) {
        self.next += 1;
        self.items.push(Toast {
            id: self.next,
            text: text.into(),
            tone,
            until: Instant::now() + TOAST_TTL,
        });
        if self.items.len() > MAX_TOASTS {
            self.items.remove(0);
        }
    }
    pub fn ok(&mut self, text: &str) {
        self.push(text, Tone::Ok);
    }
    pub fn err(&mut self, text: &str) {
        self.push(text, Tone::Danger);
    }

    /// Bottom-right overlay; click a toast to dismiss it.
    pub fn show(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        self.items.retain(|t| t.until > now);
        let Some(next_expiry) = self.items.iter().map(|t| t.until).min() else {
            return;
        };
        ctx.request_repaint_after(next_expiry - now);
        let th = theme::get();
        let mut dismissed = None;
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                for t in &self.items {
                    let r = egui::Frame::new()
                        .fill(th.raised)
                        .stroke(egui::Stroke::new(1.0, th.line_strong))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(360.0_f32.min(ctx.screen_rect().width() - 32.0));
                            ui.horizontal_wrapped(|ui| {
                                super::dot(ui, t.tone);
                                ui.add(egui::Label::new(&t.text).wrap())
                            })
                            .inner
                        })
                        .response;
                    if r.interact(egui::Sense::click()).clicked() {
                        dismissed = Some(t.id);
                    }
                }
            });
        if let Some(id) = dismissed {
            self.items.retain(|t| t.id != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded() {
        let mut t = Toasts::default();
        (0..20).for_each(|i| t.ok(&i.to_string()));
        assert_eq!(t.items.len(), MAX_TOASTS);
    }
}
