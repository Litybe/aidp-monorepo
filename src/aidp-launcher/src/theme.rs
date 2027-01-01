//! "Carnet de Bord" design tokens (mirror of `aidp-studio/src/index.css`), fonts and styling.
use crate::config::Theme;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::collections::BTreeMap;

/// Colour tokens of one theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub err: Color32,
    pub term: Color32,
    pub code_k: Color32,
}

/// Window title; `set_titlebar` finds the window by it.
pub const APP_TITLE: &str = "AIDP Launcher";

const fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// The dark tokens; the log view draws with them in both themes.
pub const DARK: Palette = Palette {
    canvas: hex(0x16130f),
    panel: hex(0x1d1913),
    card: hex(0x25201a),
    raised: hex(0x2f2921),
    line: hex(0x3a3328),
    line_strong: hex(0x51483a),
    ink: hex(0xefe6d4),
    ink_soft: hex(0xd7ccb6),
    ink_muted: hex(0xb0a48c),
    accent: hex(0x7bd88f),
    on_accent: hex(0x0b1a0f),
    err: hex(0xff8a7a),
    term: hex(0x100e0b),
    code_k: hex(0xe6c27d),
};

impl Theme {
    pub fn palette(self) -> Palette {
        match self {
            Theme::Dark => DARK,
            Theme::Light => Palette {
                canvas: hex(0xf3ecdc),
                panel: hex(0xfaf5e8),
                card: hex(0xfffdf6),
                raised: hex(0xe8dfca),
                line: hex(0xd3c7a8),
                line_strong: hex(0xb3a584),
                ink: hex(0x201a10),
                ink_soft: hex(0x3d3424),
                ink_muted: hex(0x5d523d),
                accent: hex(0x0b6b2f),
                on_accent: hex(0xffffff),
                err: hex(0xa8321f),
                term: hex(0x100e0b),
                code_k: hex(0x7a5a10),
            },
        }
    }

    pub fn egui_theme(self) -> egui::Theme {
        match self {
            Theme::Dark => egui::Theme::Dark,
            Theme::Light => egui::Theme::Light,
        }
    }
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn serif() -> FontFamily {
    FontFamily::Name("serif".into())
}
pub fn pixel() -> FontFamily {
    FontFamily::Name("pixel".into())
}

/// Registers the embedded TTF fonts; named families fall back on the default ones.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fd = FontDefinitions::default();
    let files: [(&str, &'static [u8]); 5] = [
        (
            "is400",
            include_bytes!("../assets/fonts/instrument-sans-400.ttf"),
        ),
        (
            "is600",
            include_bytes!("../assets/fonts/instrument-sans-600.ttf"),
        ),
        (
            "jb400",
            include_bytes!("../assets/fonts/jetbrains-mono-400.ttf"),
        ),
        (
            "nr500",
            include_bytes!("../assets/fonts/newsreader-500.ttf"),
        ),
        (
            "px500",
            include_bytes!("../assets/fonts/pixelify-sans-500.ttf"),
        ),
    ];
    for (name, bytes) in files {
        fd.font_data.insert(
            name.into(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
    }
    let base_prop = fd.families[&FontFamily::Proportional].clone();
    let base_mono = fd.families[&FontFamily::Monospace].clone();
    let with = |first: &str, base: &[String]| {
        let mut v = vec![first.to_string()];
        v.extend_from_slice(base);
        v
    };
    fd.families
        .insert(FontFamily::Proportional, with("is400", &base_prop));
    fd.families
        .insert(FontFamily::Monospace, with("jb400", &base_mono));
    fd.families.insert(semibold(), with("is600", &base_prop));
    fd.families.insert(serif(), with("nr500", &base_prop));
    fd.families.insert(pixel(), with("px500", &base_mono));
    ctx.set_fonts(fd);
}

/// Applies tokens, metrics and the viewport theme (title bar).
pub fn apply(ctx: &egui::Context, theme: Theme) {
    let p = theme.palette();
    ctx.set_theme(match theme {
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light => egui::ThemePreference::Light,
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match theme {
        Theme::Dark => egui::SystemTheme::Dark,
        Theme::Light => egui::SystemTheme::Light,
    }));
    let mut st = (*ctx.style_of(theme.egui_theme())).clone();
    st.visuals = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    let v = &mut st.visuals;
    v.panel_fill = p.panel;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = p.canvas;
    v.faint_bg_color = p.raised;
    v.code_bg_color = p.term;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.code_k;
    v.error_fg_color = p.err;
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.override_text_color = None;
    let r = CornerRadius::same(4);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink_soft);
    w.inactive.bg_fill = p.raised;
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::new(1.0, p.line);
    w.inactive.fg_stroke = Stroke::new(1.0, p.ink);
    w.hovered.bg_fill = p.raised;
    w.hovered.weak_bg_fill = p.raised;
    w.hovered.bg_stroke = Stroke::new(1.0, p.line_strong);
    w.hovered.fg_stroke = Stroke::new(1.0, p.ink);
    w.active.bg_fill = p.line;
    w.active.weak_bg_fill = p.line;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.ink);
    w.open.bg_fill = p.raised;
    w.open.weak_bg_fill = p.raised;
    w.open.bg_stroke = Stroke::new(1.0, p.line_strong);
    w.open.fg_stroke = Stroke::new(1.0, p.ink);
    for ws in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        ws.corner_radius = r;
        ws.expansion = 0.0;
    }
    st.spacing.combo_height = 260.0;
    st.spacing.item_spacing = egui::vec2(6.0, 6.0);
    st.spacing.button_padding = egui::vec2(8.0, 3.0);
    let sizes: BTreeMap<TextStyle, FontId> = [
        (
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (TextStyle::Heading, FontId::new(16.0, serif())),
        (
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        ),
    ]
    .into();
    st.text_styles = sizes;
    ctx.set_style_of(theme.egui_theme(), st);
    set_titlebar(theme);
}

/// Windows: dark/light caption with the panel colour. Returns false while the native
/// window is not found yet (retry on a later frame).
#[cfg(target_os = "windows")]
pub fn set_titlebar(theme: Theme) -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attr: u32,
            val: *const c_void,
            size: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    let title: Vec<u16> = format!("{APP_TITLE}\0").encode_utf16().collect();
    // SAFETY: plain Win32 calls on a handle just returned by FindWindowW; the attribute
    // values are 4-byte locals that outlive the calls.
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != GetCurrentProcessId() {
            return false;
        }
        let dark: u32 = (theme == Theme::Dark) as u32;
        let p = theme.palette().panel;
        let colorref: u32 = (p.b() as u32) << 16 | (p.g() as u32) << 8 | p.r() as u32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as _,
            4,
        );
        DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &colorref as *const _ as _, 4);
    }
    true
}

#[cfg(not(target_os = "windows"))]
pub fn set_titlebar(_theme: Theme) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const STUDIO_CSS: &str = include_str!("../../aidp-studio/src/index.css");
    const DARK_BLOCK: &str = "@theme {";
    const LIGHT_BLOCK: &str = ":root[data-theme='light'] {";

    /// `--color-<name>` as declared in the CSS block that starts with `block`.
    fn css_color(block: &str, name: &str) -> Color32 {
        let body = STUDIO_CSS.split(block).nth(1).expect(block);
        let declaration = format!("--color-{name}: #");
        let value = body.split(&declaration).nth(1).expect(name);
        hex(u32::from_str_radix(&value[..6], 16).expect(name))
    }

    #[test]
    fn tokens_match_studio_css() {
        for (theme, block) in [(Theme::Dark, DARK_BLOCK), (Theme::Light, LIGHT_BLOCK)] {
            let palette = theme.palette();
            for (name, color) in [
                ("canvas", palette.canvas),
                ("panel", palette.panel),
                ("card", palette.card),
                ("raised", palette.raised),
                ("line", palette.line),
                ("line-strong", palette.line_strong),
                ("ink", palette.ink),
                ("ink-soft", palette.ink_soft),
                ("ink-muted", palette.ink_muted),
                ("accent", palette.accent),
                ("on-accent", palette.on_accent),
                ("err", palette.err),
                ("term", palette.term),
                ("code-k", palette.code_k),
            ] {
                assert_eq!(color, css_color(block, name), "{block} {name}");
            }
        }
    }
}
