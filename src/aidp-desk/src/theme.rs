//! Dark theme only. Tokens come from `aidp-studio/src/index.css` (OKLCH converted once at startup).
use egui::{Color32, Context, FontFamily, FontId, TextStyle};
use std::sync::OnceLock;

pub struct Theme {
    // Surfaces, darkest to lightest.
    pub canvas: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    // Text.
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_muted: Color32,
    pub ink_faint: Color32,
    // Accent (sky).
    pub accent: Color32,
    pub accent_strong: Color32,
    pub accent_soft: Color32,
    // Status colours.
    pub success: Color32,
    pub failure: Color32,
    pub running: Color32,
    pub pending: Color32,
    pub human: Color32,
}

/// Spacing scale (points).
pub const GAP: f32 = 8.0;
pub const PAD: f32 = 12.0;
pub const RADIUS: u8 = 8;
pub const SIDEBAR_W: f32 = 184.0;

fn oklch(l: f32, c: f32, h_deg: f32) -> Color32 {
    let (a, b) = (c * h_deg.to_radians().cos(), c * h_deg.to_radians().sin());
    let (l_, m_, s_) = (
        (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3),
        (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3),
        (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3),
    );
    let lin = [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_93 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_4 * s_,
        -0.004_196_086 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ];
    let g = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        let v = if x <= 0.003_130_8 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round() as u8
    };
    Color32::from_rgb(g(lin[0]), g(lin[1]), g(lin[2]))
}

const fn hex(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn get() -> &'static Theme {
    static T: OnceLock<Theme> = OnceLock::new();
    T.get_or_init(|| {
        let accent = oklch(0.72, 0.14, 235.0);
        Theme {
            canvas: oklch(0.145, 0.02, 262.0),
            panel: oklch(0.175, 0.022, 262.0),
            card: oklch(0.205, 0.024, 262.0),
            raised: oklch(0.24, 0.026, 262.0),
            line: oklch(0.29, 0.025, 262.0),
            line_strong: oklch(0.36, 0.028, 262.0),
            ink: oklch(0.94, 0.01, 262.0),
            ink_soft: oklch(0.84, 0.015, 262.0),
            ink_muted: oklch(0.72, 0.02, 262.0),
            ink_faint: oklch(0.56, 0.02, 262.0),
            accent,
            accent_strong: oklch(0.62, 0.16, 240.0),
            accent_soft: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36),
            success: hex(0x3f, 0xb9, 0x50),
            failure: hex(0xf8, 0x51, 0x49),
            running: hex(0xd2, 0x99, 0x22),
            pending: hex(0x8b, 0x94, 0x9e),
            human: hex(0xa3, 0x71, 0xf7),
        }
    })
}

/// Installs visuals, text sizes and spacing. Default egui fonts (no font file loaded: RAM and exe size stay small).
pub fn apply(ctx: &Context) {
    let t = get();
    let mut v = egui::Visuals::dark();
    v.panel_fill = t.canvas;
    v.window_fill = t.card;
    v.extreme_bg_color = t.panel;
    v.faint_bg_color = t.card;
    v.window_stroke = egui::Stroke::new(1.0, t.line);
    v.override_text_color = Some(t.ink);
    v.hyperlink_color = t.accent;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = egui::Stroke::new(1.0, t.accent);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.card;
    w.noninteractive.bg_stroke = egui::Stroke::new(1.0, t.line);
    for (s, fill) in [
        (&mut w.inactive, t.raised),
        (&mut w.hovered, t.line),
        (&mut w.active, t.line_strong),
        (&mut w.open, t.raised),
    ] {
        s.bg_fill = fill;
        s.weak_bg_fill = fill;
        s.corner_radius = RADIUS.into();
    }
    w.hovered.bg_stroke = egui::Stroke::new(1.0, t.accent);
    // Dark only, whatever the system theme says.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(GAP, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(22.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into();
        s.animation_time = 0.0; // no animations: nothing ever asks for a repaint by itself
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_sanity() {
        let c = get().canvas;
        assert!(c.b() > c.r() && c.r() < 40, "dark blue-ish slate: {c:?}");
        assert!(get().ink.r() > 220);
    }
}
