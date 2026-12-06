//! Readability: sizes, line height and the calm palette of the graphical view.
use super::Readability;
use egui::{
    pos2, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, RichText, TextStyle, Ui,
};

pub struct View {
    pub size: f32,
    pub lh: f32,
    pub soft: bool,
    pub text: Color32,
    pub dim: Color32,
    pub card: Color32,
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

    pub fn dim(&self, s: impl Into<String>) -> RichText {
        self.txt(s).color(self.dim).size(self.size * 0.9)
    }

    pub fn mono(&self, s: impl Into<String>) -> RichText {
        RichText::new(s)
            .font(FontId::new(self.size * 0.9, FontFamily::Monospace))
            .line_height(Some(self.size * self.lh))
    }

    /// A padded card with a colored left border.
    pub fn card(&self, ui: &mut Ui, bar: Color32, fill: Color32, add: impl FnOnce(&mut Ui)) {
        let out = egui::Frame::new()
            .fill(fill)
            .corner_radius(8)
            .inner_margin(Margin {
                left: 16,
                right: 14,
                top: 10,
                bottom: 10,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
        let r = out.response.rect;
        ui.painter().rect_filled(
            Rect::from_min_max(r.min, pos2(r.min.x + 4.0, r.max.y)),
            CornerRadius {
                nw: 8,
                sw: 8,
                ne: 0,
                se: 0,
            },
            bar,
        );
    }
}
