//! Dark theme only: every token, size and font id of the app lives here.
use egui::epaint::Shadow;
use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::{Arc, OnceLock};

pub struct Theme {
    pub canvas: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub selected: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_muted: Color32,
    pub ink_faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub failure: Color32,
    pub running: Color32,
    pub pending: Color32,
    pub human: Color32,
    pub info: Color32,
}

pub const GAP: f32 = 8.0;
pub const PAD: f32 = 12.0;
pub const CARD_PAD: i8 = 14;
pub const CARD_GAP: f32 = 12.0;
pub const PAGE_MARGIN: i8 = 24;
pub const RADIUS: u8 = 8;
pub const RADIUS_BTN: u8 = 6;
pub const RADIUS_DIALOG: u8 = 10;
pub const SIDEBAR_W: f32 = 232.0;
pub const TOPBAR_H: f32 = 40.0;
pub const STATUSBAR_H: f32 = 26.0;
pub const NAV_ROW_H: f32 = 30.0;
pub const BTN_H: f32 = 28.0;
pub const COLUMN_MAX_W: f32 = 980.0;

pub const SIZE_BODY: f32 = 13.0;
pub const SIZE_SMALL: f32 = 11.5;
pub const SIZE_SECTION: f32 = 15.0;
pub const SIZE_PAGE: f32 = 20.0;

pub const BOLD: &str = "bold";

pub fn bold_family() -> FontFamily {
    FontFamily::Name(BOLD.into())
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

const fn hex(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn get() -> &'static Theme {
    static T: OnceLock<Theme> = OnceLock::new();
    T.get_or_init(|| {
        let accent = hex(0xe5, 0xa1, 0x3a);
        Theme {
            canvas: hex(0x0e, 0x0e, 0x0f),
            panel: hex(0x14, 0x14, 0x15),
            card: hex(0x1a, 0x1a, 0x1c),
            raised: hex(0x22, 0x22, 0x25),
            selected: hex(0x2a, 0x2a, 0x2e),
            line: hex(0x26, 0x26, 0x29),
            line_strong: hex(0x34, 0x34, 0x38),
            ink: hex(0xed, 0xed, 0xed),
            ink_soft: hex(0xc4, 0xc4, 0xc8),
            ink_muted: hex(0xa1, 0xa1, 0xa6),
            ink_faint: hex(0x6e, 0x6e, 0x73),
            accent,
            on_accent: hex(0x1a, 0x12, 0x04),
            success: hex(0x3f, 0xb9, 0x50),
            failure: hex(0xf0, 0x55, 0x4d),
            running: accent,
            pending: hex(0x8b, 0x8b, 0x92),
            human: hex(0xa7, 0x8b, 0xf0),
            info: hex(0x5b, 0x9d, 0xff),
        }
    })
}

fn install_fonts(ctx: &Context) {
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut defs = FontDefinitions::default();
    let mut load = |file: &str| -> Option<String> {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        defs.font_data
            .insert(file.to_string(), Arc::new(FontData::from_owned(bytes)));
        Some(file.to_string())
    };
    let regular = load("segoeui.ttf");
    let bold_face = load("segoeuib.ttf");
    let symbols: Vec<String> = ["seguisym.ttf", "seguiemj.ttf"]
        .iter()
        .filter_map(|f| load(f))
        .collect();
    let mono: Vec<String> = ["CascadiaMono.ttf", "consola.ttf"]
        .iter()
        .filter_map(|f| load(f))
        .collect();
    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    let mut head: Vec<String> = regular.into_iter().collect();
    head.extend(symbols.iter().cloned());
    prop.splice(0..0, head);
    let mut bold_chain: Vec<String> = bold_face.into_iter().collect();
    bold_chain.extend(prop.iter().cloned());
    let m = defs.families.entry(FontFamily::Monospace).or_default();
    let mut head = mono;
    head.extend(symbols);
    m.splice(0..0, head);
    defs.families
        .insert(FontFamily::Name(BOLD.into()), bold_chain);
    ctx.set_fonts(defs);
}

pub fn apply(ctx: &Context) {
    install_fonts(ctx);
    let t = get();
    let mut v = egui::Visuals::dark();
    v.panel_fill = t.canvas;
    v.window_fill = t.card;
    v.extreme_bg_color = t.panel;
    v.faint_bg_color = t.panel;
    v.code_bg_color = t.panel;
    v.window_stroke = Stroke::new(1.0, t.line);
    v.window_corner_radius = RADIUS_DIALOG.into();
    v.menu_corner_radius = RADIUS_DIALOG.into();
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = v.window_shadow;
    v.override_text_color = None;
    v.hyperlink_color = t.info;
    v.warn_fg_color = t.running;
    v.error_fg_color = t.failure;
    v.selection.bg_fill = alpha(t.accent, 34);
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.slider_trailing_fill = true;
    v.striped = false;
    v.indent_has_left_vline = false;
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.card;
    w.noninteractive.weak_bg_fill = t.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.ink);
    w.noninteractive.corner_radius = RADIUS.into();
    let states = [
        (&mut w.inactive, t.card, t.line, t.ink_soft),
        (&mut w.hovered, t.raised, t.line_strong, t.ink),
        (&mut w.active, t.selected, t.line_strong, t.ink),
        (&mut w.open, t.raised, t.line_strong, t.ink),
    ];
    for (s, fill, stroke, fg) in states {
        s.bg_fill = fill;
        s.weak_bg_fill = fill;
        s.bg_stroke = Stroke::new(1.0, stroke);
        s.fg_stroke = Stroke::new(1.0, fg);
        s.corner_radius = RADIUS_BTN.into();
        s.expansion = 0.0;
    }
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(GAP, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size = egui::vec2(36.0, BTN_H);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.window_margin = egui::Margin::same(CARD_PAD);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating_width = 3.0;
        s.text_styles = [
            (TextStyle::Heading, bold(SIZE_PAGE)),
            (
                TextStyle::Body,
                FontId::new(SIZE_BODY, FontFamily::Proportional),
            ),
            (
                TextStyle::Button,
                FontId::new(SIZE_BODY, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(SIZE_SMALL, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(12.5, FontFamily::Monospace),
            ),
        ]
        .into();
        s.animation_time = 0.0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_sanity() {
        let c = get().canvas;
        assert!(
            c.b().abs_diff(c.r()) <= 2 && c.r() < 20,
            "neutral near-black: {c:?}"
        );
        assert!(get().ink.r() > 220);
    }
}
