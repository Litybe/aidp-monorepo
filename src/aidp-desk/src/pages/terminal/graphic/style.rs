//! Readability: sizes, line height and the calm palette of the graphical view.
use super::Readability;
use crate::theme::conv;
use egui::{Color32, Margin, RichText, TextStyle, Ui};

pub struct View {
    pub size: f32,
    pub lh: f32,
    pub text: Color32,
    pub dim: Color32,
    pub card: Color32,
    pub line: Color32,
    pub user: Color32,
    pub field: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub blue: Color32,
    pub red: Color32,
    pub warn: Color32,
}

impl View {
    pub fn new(r: &Readability) -> Self {
        use crate::theme::conv as t;
        Self {
            size: r.font_size.clamp(10.0, 40.0),
            lh: r.line_spacing.clamp(1.0, 2.5),
            text: t::INK,
            dim: t::INK_MUTED,
            card: t::PANEL,
            line: t::LINE,
            user: t::RAISED,
            field: t::CANVAS,
            green: t::OK,
            amber: t::ACCENT,
            blue: t::ACCENT,
            red: t::ERR,
            warn: t::ACCENT,
        }
    }

    /// Scales every text style of `ui` and applies the soft colors; call inside a `ui.scope`.
    pub fn apply(&self, ui: &mut Ui) {
        let s = self.size;
        let style = ui.style_mut();
        for (ts, f) in style.text_styles.iter_mut() {
            let (family, size) = match ts {
                TextStyle::Small => (conv::SANS, s * 0.85),
                TextStyle::Monospace => (conv::MONO, s * 0.92),
                TextStyle::Heading => (conv::SANS_SEMI, s * 1.25),
                _ => (conv::SANS, s),
            };
            *f = conv::font(family, size);
        }
        style.spacing.item_spacing.y = 6.0 + s * (self.lh - 1.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = s * 1.9;
        style.visuals.override_text_color = Some(self.text);
        style.visuals.extreme_bg_color = self.field;
        style.visuals.hyperlink_color = self.blue;
        style.visuals.selection.bg_fill = crate::theme::alpha(conv::ACCENT, 36);
        style.visuals.selection.stroke = egui::Stroke::new(1.0, conv::ACCENT);
        let w = &mut style.visuals.widgets;
        w.noninteractive.bg_stroke.color = conv::LINE;
        for (st, fill) in [
            (&mut w.inactive, conv::RAISED),
            (&mut w.hovered, conv::LINE),
            (&mut w.active, conv::LINE),
        ] {
            st.weak_bg_fill = fill;
            st.bg_fill = fill;
            st.bg_stroke = egui::Stroke::new(1.0, conv::LINE_STRONG);
            st.corner_radius = conv::R_MD.into();
        }
    }

    pub fn txt(&self, s: impl Into<String>) -> RichText {
        RichText::new(s)
            .size(self.size)
            .line_height(Some(self.size * self.lh))
    }

    fn fmt(&self, size: f32, color: Color32) -> egui::TextFormat {
        egui::TextFormat {
            font_id: conv::font(conv::SANS, size),
            color,
            line_height: Some(self.size * self.lh),
            ..Default::default()
        }
    }

    /// Like `txt`, for text holding Phosphor icons; `Color32::PLACEHOLDER` keeps the widget colour.
    pub fn ico(&self, s: &str, color: Color32) -> egui::text::LayoutJob {
        crate::theme::icon_job(s, self.fmt(self.size, color))
    }

    pub fn dim(&self, s: impl Into<String>) -> RichText {
        self.txt(s).color(self.dim).size(self.size * 0.9)
    }

    pub fn mono(&self, s: impl Into<String>) -> RichText {
        RichText::new(s)
            .font(conv::font(conv::MONO, self.size * 0.9))
            .line_height(Some(self.size * self.lh))
    }

    /// A bordered panel (`rounded-md border bg-card`); `bar` is the border colour (accent for a permission).
    pub fn card(&self, ui: &mut Ui, bar: Color32, fill: Color32, add: impl FnOnce(&mut Ui)) {
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, bar))
            .corner_radius(conv::R_MD)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
    }

    /// The user bubble: compact, right-aligned, at most `frac` of the width.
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
                .corner_radius(conv::R_MD)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), add)
                });
        });
    }

    /// Primary button: amber fill, dark text.
    pub fn primary(&self, text: &str) -> egui::Button<'static> {
        egui::Button::new(
            self.txt(text)
                .color(conv::ON_ACCENT)
                .font(conv::font(conv::SANS_MEDIUM, self.size)),
        )
        .fill(conv::ACCENT)
        .stroke(egui::Stroke::NONE)
    }

    /// The pixel font id of an agent, amber, 12 px at least.
    pub fn agent_id(&self, id: &str) -> RichText {
        RichText::new(id.to_uppercase())
            .font(conv::pixel(conv::PIXEL_MIN))
            .color(conv::ACCENT)
    }

    /// A 20 px header badge: outline, tone-coloured mono text, 2 px radius.
    pub fn chip(&self, ui: &mut Ui, tone: Color32, text: &str) -> egui::Response {
        let job = crate::theme::icon_job(
            text,
            egui::TextFormat {
                font_id: conv::font(conv::MONO_MEDIUM, 11.0),
                color: tone,
                ..Default::default()
            },
        );
        let galley = ui.fonts(|f| f.layout_job(job));
        let size = egui::vec2(galley.size().x + 12.0, conv::CHIP_H);
        let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click());
        let line = if r.hovered() {
            conv::LINE_STRONG
        } else {
            conv::LINE
        };
        ui.painter().rect_stroke(
            rect,
            conv::R_XS,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            egui::pos2(rect.min.x + 6.0, rect.center().y - galley.size().y / 2.0),
            galley,
            tone,
        );
        r
    }
}
