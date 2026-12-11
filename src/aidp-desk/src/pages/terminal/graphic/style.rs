//! Readability: sizes, line height and the calm palette of the graphical view.
use super::Readability;
use egui::{Color32, FontFamily, FontId, Margin, RichText, TextStyle, Ui};

pub struct View {
    pub size: f32,
    pub lh: f32,
    pub soft: bool,
    pub text: Color32,
    pub dim: Color32,
    pub card: Color32,
    pub line: Color32,
    pub user: Color32,
    pub field: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub blue: Color32,
    pub violet: Color32,
    pub red: Color32,
    pub warn: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl View {
    pub fn new(r: &Readability) -> Self {
        let size = r.font_size.clamp(10.0, 40.0);
        let soft = r.soft_theme;
        Self {
            size,
            lh: r.line_spacing.clamp(1.0, 2.5),
            soft,
            // Warm off-white on dark grey; never pure white on black.
            text: if soft {
                c(0xE2, 0xDB, 0xCD)
            } else {
                c(0xF2, 0xEE, 0xE6)
            },
            dim: if soft {
                c(0xA8, 0xA2, 0x97)
            } else {
                c(0xB8, 0xB3, 0xA9)
            },
            card: if soft {
                c(0x2E, 0x2D, 0x32)
            } else {
                c(0x24, 0x24, 0x28)
            },
            line: c(0x40, 0x3F, 0x46),
            user: if soft {
                c(0x36, 0x3A, 0x42)
            } else {
                c(0x2B, 0x33, 0x40)
            },
            field: if soft {
                c(0x26, 0x25, 0x2A)
            } else {
                c(0x1A, 0x1A, 0x1D)
            },
            green: c(0x8F, 0xB3, 0x8A),
            amber: c(0xC4, 0xA6, 0x72),
            blue: c(0x7F, 0xA6, 0xC9),
            violet: c(0xA0, 0x93, 0xBF),
            red: c(0xD3, 0x7C, 0x74),
            warn: c(0xDB, 0xA6, 0x5C),
        }
    }

    /// Scales every text style of `ui` and applies the soft colors; call inside a `ui.scope`.
    pub fn apply(&self, ui: &mut Ui) {
        let s = self.size;
        let style = ui.style_mut();
        for (ts, f) in style.text_styles.iter_mut() {
            f.size = match ts {
                TextStyle::Small => s * 0.85,
                TextStyle::Monospace => s * 0.92,
                TextStyle::Heading => s * 1.25,
                _ => s,
            };
        }
        style.spacing.item_spacing.y = 6.0 + s * (self.lh - 1.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = s * 1.9;
        style.visuals.override_text_color = Some(self.text);
        style.visuals.extreme_bg_color = self.field;
        style.visuals.hyperlink_color = self.blue;
        if self.soft {
            let w = &mut style.visuals.widgets;
            w.inactive.weak_bg_fill = c(0x3A, 0x39, 0x40);
            w.hovered.weak_bg_fill = c(0x45, 0x44, 0x4C);
            w.noninteractive.bg_stroke.color = c(0x40, 0x3F, 0x46);
        }
    }

    pub fn txt(&self, s: impl Into<String>) -> RichText {
        RichText::new(s)
            .size(self.size)
            .line_height(Some(self.size * self.lh))
    }

    fn fmt(&self, size: f32, color: Color32) -> egui::TextFormat {
        egui::TextFormat {
            font_id: FontId::proportional(size),
            color,
            line_height: Some(self.size * self.lh),
            ..Default::default()
        }
    }

    /// Like `txt`, for text holding Phosphor icons; `Color32::PLACEHOLDER` keeps the widget colour.
    pub fn ico(&self, s: &str, color: Color32) -> egui::text::LayoutJob {
        crate::theme::icon_job(s, self.fmt(self.size, color))
    }

    pub fn ico_dim(&self, s: &str) -> egui::text::LayoutJob {
        crate::theme::icon_job(s, self.fmt(self.size * 0.9, self.dim))
    }

    pub fn dim(&self, s: impl Into<String>) -> RichText {
        self.txt(s).color(self.dim).size(self.size * 0.9)
    }

    pub fn mono(&self, s: impl Into<String>) -> RichText {
        RichText::new(s)
            .font(FontId::new(self.size * 0.9, FontFamily::Monospace))
            .line_height(Some(self.size * self.lh))
    }

    /// A padded card with a thin border tinted by `bar`.
    pub fn card(&self, ui: &mut Ui, bar: Color32, fill: Color32, add: impl FnOnce(&mut Ui)) {
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, bar.linear_multiply(0.6)))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
    }

    /// A chat bubble capped at `frac` of the width, right-aligned when `right`.
    pub fn bubble(
        &self,
        ui: &mut Ui,
        right: bool,
        frac: f32,
        fill: Color32,
        add: impl FnOnce(&mut Ui),
    ) {
        let w = ui.available_width() * frac;
        let layout = if right {
            egui::Layout::right_to_left(egui::Align::Min)
        } else {
            egui::Layout::left_to_right(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            ui.set_max_width(w);
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, self.line))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), add)
                });
        });
    }
}
