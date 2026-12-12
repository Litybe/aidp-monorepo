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

/// Row / button hover fill (selected rows use `raised`).
pub const HOVER: Color32 = Color32::from_rgb(0x27, 0x2a, 0x30);
pub const GAP: f32 = 8.0;
pub const PAD: f32 = 12.0;
pub const CARD_PAD: i8 = 16;
pub const CARD_GAP: f32 = 12.0;
pub const PAGE_MARGIN: i8 = 28;
pub const RADIUS: u8 = 10;
pub const RADIUS_BTN: u8 = 7;
pub const RADIUS_INPUT: u8 = 8;
pub const RADIUS_DIALOG: u8 = 12;
pub const SIDEBAR_W: f32 = 240.0;
pub const TOPBAR_H: f32 = 48.0;
pub const STATUSBAR_H: f32 = 28.0;
pub const NAV_ROW_H: f32 = 32.0;
pub const BTN_H: f32 = 30.0;
pub const INPUT_H: f32 = 32.0;
pub const COLUMN_MAX_W: f32 = 980.0;

pub const SIZE_BODY: f32 = 13.0;
pub const SIZE_SMALL: f32 = 11.5;
pub const SIZE_SECTION: f32 = 14.0;
pub const SIZE_LABEL: f32 = 11.0;
pub const SIZE_MONO: f32 = 12.0;
pub const SIZE_PAGE: f32 = 20.0;

/// Width breakpoints (available width, px): rows switch from right-aligned to inline / icon-only.
pub const BP_COMPACT: f32 = 520.0;
/// Small stacks (header actions, short card rows).
pub const BP_NARROW: f32 = 600.0;
/// Multi-column pages stack into one column.
pub const BP_STACK: f32 = 720.0;

pub const BOLD: &str = "bold";
pub const MEDIUM: &str = "medium";

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM.into()))
}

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
        let accent = hex(0x6b, 0x9b, 0xff);
        Theme {
            canvas: hex(0x0f, 0x10, 0x12),
            panel: hex(0x13, 0x14, 0x17),
            card: hex(0x17, 0x18, 0x1c),
            raised: hex(0x1f, 0x21, 0x26),
            selected: hex(0x1f, 0x21, 0x26),
            line: hex(0x24, 0x26, 0x2c),
            line_strong: hex(0x30, 0x33, 0x3a),
            ink: hex(0xec, 0xec, 0xef),
            ink_soft: hex(0xb6, 0xb8, 0xbf),
            ink_muted: hex(0x8d, 0x90, 0x99),
            ink_faint: hex(0x8d, 0x90, 0x99),
            accent,
            on_accent: hex(0x0b, 0x10, 0x20),
            success: hex(0x3f, 0xb9, 0x7a),
            failure: hex(0xf0, 0x62, 0x5a),
            running: hex(0xe5, 0xa1, 0x3a),
            pending: hex(0x8d, 0x90, 0x99),
            human: hex(0xb0, 0x8c, 0xf5),
            info: accent,
        }
    })
}

fn install_fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let mut embed = |name: &str, bytes: &'static [u8]| {
        defs.font_data
            .insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
        name.to_string()
    };
    let regular = embed(
        "Inter-Regular",
        include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    );
    let medium = embed(
        "Inter-Medium",
        include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    );
    let semibold = embed(
        "Inter-SemiBold",
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    );
    let mono = embed(
        "JetBrainsMono-Regular",
        include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    );
    // Windows symbol fonts stay as fallback so glyphs outside Inter still render.
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut load = |file: &str| -> Option<String> {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        defs.font_data
            .insert(file.to_string(), Arc::new(FontData::from_owned(bytes)));
        Some(file.to_string())
    };
    let symbols: Vec<String> = ["seguisym.ttf", "seguiemj.ttf"]
        .iter()
        .filter_map(|f| load(f))
        .collect();
    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, regular);
    prop.splice(1..1, symbols.iter().cloned());
    let rest = prop.clone();
    for (name, face) in [(BOLD, semibold), (MEDIUM, medium)] {
        let mut chain = vec![face];
        chain.extend(rest.iter().skip(1).cloned());
        defs.families.insert(FontFamily::Name(name.into()), chain);
    }
    for (name, file) in conv::FONTS {
        defs.font_data
            .insert((*name).to_string(), Arc::new(FontData::from_static(file)));
        let mut chain = vec![(*name).to_string()];
        chain.extend(symbols.iter().cloned());
        defs.families
            .insert(FontFamily::Name((*name).into()), chain);
    }
    let m = defs.families.entry(FontFamily::Monospace).or_default();
    m.insert(0, mono);
    m.splice(1..1, symbols);
    egui_phosphor::add_to_fonts(&mut defs, egui_phosphor::Variant::Regular);
    // Phosphor sits in the private-use area where Inter has other glyphs, and it maps Latin letters itself:
    // it goes second in every text family (so bold labels still find icons) and alone in ICONS, which
    // painted icons use to dodge Inter's colliding glyphs.
    let icons = "phosphor".to_string();
    for list in defs.families.values_mut() {
        list.retain(|n| *n != icons);
        list.insert(1.min(list.len()), icons.clone());
    }
    defs.families
        .insert(FontFamily::Name(ICONS.into()), vec![icons]);
    ctx.set_fonts(defs);
}

/// Conversation page of the graphic terminal: the exact tokens of the Studio page (`src/aidp-studio/src/index.css`
/// scope `.s-scope`, `SessionPage.tsx`, `SessionDetails.tsx`, `SessionStatus.tsx`); keep both in step.
pub mod conv {
    use egui::{Color32, FontFamily, FontId};

    const fn hex(r: u8, g: u8, b: u8) -> Color32 {
        Color32::from_rgb(r, g, b)
    }

    pub const CANVAS: Color32 = hex(0x11, 0x12, 0x14);
    pub const PANEL: Color32 = hex(0x17, 0x18, 0x1b);
    pub const RAISED: Color32 = hex(0x1e, 0x20, 0x24);
    pub const LINE: Color32 = hex(0x2a, 0x2c, 0x31);
    pub const LINE_STRONG: Color32 = hex(0x3a, 0x3d, 0x43);
    pub const INK: Color32 = hex(0xe6, 0xe4, 0xdf);
    pub const INK_MUTED: Color32 = hex(0xa3, 0xa1, 0x9b);
    pub const INK_FAINT: Color32 = hex(0x96, 0x94, 0x8e);
    pub const ACCENT: Color32 = hex(0xe8, 0xa3, 0x3d);
    pub const ON_ACCENT: Color32 = hex(0x17, 0x13, 0x0a);
    pub const OK: Color32 = hex(0x5f, 0xbf, 0x84);
    pub const ERR: Color32 = hex(0xf0, 0x70, 0x6a);
    pub const MERGED: Color32 = hex(0x9c, 0x8c, 0xd8);

    /// Tailwind `rounded-md` / `rounded-sm` / `rounded-xs`.
    pub const R_MD: u8 = 6;
    pub const R_SM: u8 = 4;
    pub const R_XS: u8 = 2;
    /// Reading column (`max-w-[1100px]`), tool row height (`h-7`), chip height (`h-5`).
    pub const COLUMN_W: f32 = 1100.0;
    pub const ROW_H: f32 = 28.0;
    pub const CHIP_H: f32 = 20.0;
    /// Gap between two feed items (`mt-4`) and between two tool lines (`mt-0.5`).
    pub const GAP_ITEM: f32 = 16.0;
    pub const GAP_TOOL: f32 = 2.0;
    /// Agent ids in the pixel font are never below 12 px.
    pub const PIXEL_MIN: f32 = 12.0;

    pub const SANS: &str = "plex-sans";
    pub const SANS_MEDIUM: &str = "plex-sans-medium";
    pub const SANS_SEMI: &str = "plex-sans-semibold";
    pub const MONO: &str = "plex-mono";
    pub const MONO_MEDIUM: &str = "plex-mono-medium";
    pub const PIXEL: &str = "silkscreen";

    pub(super) const FONTS: &[(&str, &[u8])] = &[
        (
            SANS,
            include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
        ),
        (
            SANS_MEDIUM,
            include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf"),
        ),
        (
            SANS_SEMI,
            include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
        ),
        (
            MONO,
            include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"),
        ),
        (
            MONO_MEDIUM,
            include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf"),
        ),
        (
            PIXEL,
            include_bytes!("../assets/fonts/Silkscreen-Regular.ttf"),
        ),
    ];

    pub fn font(family: &str, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(family.into()))
    }

    pub fn pixel(size: f32) -> FontId {
        font(PIXEL, size.max(PIXEL_MIN))
    }
}

/// Font family holding only Phosphor.
pub const ICONS: &str = "icons";

/// `text` as a layout job where Phosphor codepoints use [`ICONS`] (Inter owns those private-use codepoints otherwise).
pub fn icon_job(text: &str, base: egui::TextFormat) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let is_icon = is_icon_char(c);
        let end = rest
            .char_indices()
            .find(|&(_, ch)| is_icon_char(ch) != is_icon)
            .map_or(rest.len(), |(i, _)| i);
        let mut fmt = base.clone();
        if is_icon {
            fmt.font_id = icon(fmt.font_id.size);
        }
        job.append(&rest[..end], 0.0, fmt);
        rest = &rest[end..];
    }
    job
}

fn is_icon_char(c: char) -> bool {
    ('\u{E000}'..='\u{F8FF}').contains(&c)
}

pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICONS.into()))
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
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(128),
    };
    v.popup_shadow = v.window_shadow;
    v.override_text_color = None;
    v.hyperlink_color = t.info;
    v.warn_fg_color = t.running;
    v.error_fg_color = t.failure;
    v.selection.bg_fill = alpha(t.accent, 36);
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
        (&mut w.hovered, HOVER, t.line_strong, t.ink),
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
        s.spacing.combo_height = 260.0;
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
                FontId::new(SIZE_MONO, FontFamily::Monospace),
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
    fn icon_job_puts_icons_in_the_icons_family() {
        let job = icon_job(
            &format!("{} Réessayer", egui_phosphor::regular::ARROW_CLOCKWISE),
            egui::TextFormat::default(),
        );
        assert_eq!(job.sections.len(), 2);
        assert_eq!(
            job.sections[0].format.font_id.family,
            FontFamily::Name(ICONS.into())
        );
        assert_eq!(
            job.sections[1].format.font_id.family,
            FontFamily::Proportional
        );
        assert_eq!(
            job.text,
            format!("{} Réessayer", egui_phosphor::regular::ARROW_CLOCKWISE)
        );
    }

    #[test]
    fn palette_sanity() {
        let c = get().canvas;
        assert!(
            c.b().abs_diff(c.r()) <= 4 && c.r() < 20,
            "neutral near-black: {c:?}"
        );
        assert!(get().ink.r() > 220);
    }
}
