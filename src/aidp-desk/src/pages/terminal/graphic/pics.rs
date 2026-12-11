//! Images of the chat: fetched from the daemon (`GET /sessions/{id}/files?path=`), decoded off the
//! UI thread, drawn pixel-perfect (nearest) as thumbnails; a click opens them full screen.
use super::net::Net;
use egui::{ColorImage, Context, Id, Sense, TextureHandle, TextureOptions, Ui};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Longest side of a thumbnail, in points.
const THUMB: f32 = 256.0;
/// Wait before a failed image is asked again, and how many asks one image gets.
const RETRY_AFTER: Duration = Duration::from_secs(5);
const MAX_TRIES: u8 = 3;

enum Slot {
    Loading,
    Failed(Instant),
    Ready(TextureHandle),
}

pub struct Pics {
    ctx: Context,
    net: Net,
    slots: HashMap<String, Slot>,
    tries: HashMap<String, u8>,
    /// Daemon session the files are asked from.
    pub session: Option<String>,
    /// Image shown full screen.
    pub open: Option<String>,
}

/// Size of a `w`x`h` image in a `max` box: whole-number zoom when it grows (crisp pixels), else shrunk.
pub fn fit(w: f32, h: f32, max: f32) -> (f32, f32) {
    if w <= 0.0 || h <= 0.0 {
        return (0.0, 0.0);
    }
    let scale = (max / w).min(max / h);
    let scale = if scale >= 1.0 { scale.floor() } else { scale };
    (w * scale, h * scale)
}

/// Extension check before a path from the daemon reaches the OS.
pub fn is_image_path(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        ["png", "jpg", "jpeg", "gif", "webp"]
            .iter()
            .any(|known| known.eq_ignore_ascii_case(ext))
    })
}

impl Pics {
    pub fn new(ctx: Context, net: Net) -> Self {
        Self {
            ctx,
            net,
            slots: HashMap::new(),
            tries: HashMap::new(),
            session: None,
            open: None,
        }
    }

    fn texture(&mut self, path: &str) -> Option<TextureHandle> {
        match self.slots.get(path) {
            Some(Slot::Ready(tex)) => Some(tex.clone()),
            Some(Slot::Loading) => None,
            Some(Slot::Failed(at)) => {
                let at = *at;
                let tries = self.tries.get(path).copied().unwrap_or(0);
                if tries >= MAX_TRIES {
                    return None;
                }
                let wait = RETRY_AFTER.saturating_sub(at.elapsed());
                if wait.is_zero() {
                    self.fetch(path);
                } else {
                    self.ctx.request_repaint_after(wait);
                }
                None
            }
            None => {
                self.fetch(path);
                None
            }
        }
    }

    fn fetch(&mut self, path: &str) {
        let Some(session) = self.session.clone() else {
            return;
        };
        self.slots.insert(path.to_string(), Slot::Loading);
        *self.tries.entry(path.to_string()).or_insert(0) += 1;
        self.net.fetch_image(&session, path);
    }

    /// A decoded image (UI thread); `None` marks a fetch or decode failure.
    pub fn finish(&mut self, path: String, image: Option<ColorImage>) {
        let slot = match image {
            Some(img) => Slot::Ready(self.ctx.load_texture(&path, img, TextureOptions::NEAREST)),
            None => Slot::Failed(Instant::now()),
        };
        self.slots.insert(path, slot);
    }

    /// Thumbnail of `path`; a click asks for the full screen view.
    pub fn thumb(&mut self, ui: &mut Ui, path: &str) {
        self.thumb_sized(ui, path, THUMB);
    }

    /// Like `thumb`, in a `max` box.
    pub fn thumb_sized(&mut self, ui: &mut Ui, path: &str, max: f32) {
        match self.texture(path) {
            Some(tex) => {
                let [w, h] = tex.size();
                let (w, h) = fit(w as f32, h as f32, max);
                let r = ui
                    .add(egui::Image::new((tex.id(), egui::vec2(w, h))).sense(Sense::click()))
                    .on_hover_text(path);
                if r.clicked() {
                    self.open = Some(path.to_string());
                }
            }
            None if matches!(self.slots.get(path), Some(Slot::Failed(_))) => {
                ui.weak(format!("Image illisible : {path}"));
            }
            None => {
                ui.weak("Image…");
            }
        }
    }

    /// The full screen overlay when an image is open: click or Esc closes, a button opens the file.
    pub fn lightbox(&mut self, ctx: &Context) {
        let Some(path) = self.open.clone() else {
            return;
        };
        let screen = ctx.screen_rect();
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let tex = self.texture(&path);
        let served = tex.is_some();
        egui::Area::new(Id::new(("pics_lightbox", &path)))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, bg) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(235));
                if let Some(tex) = tex {
                    let [w, h] = tex.size();
                    let max = (screen.width() - 80.0)
                        .min(screen.height() - 80.0)
                        .max(32.0);
                    let (w, h) = fit(w as f32, h as f32, max);
                    let at = egui::Rect::from_center_size(rect.center(), egui::vec2(w, h));
                    ui.put(at, egui::Image::new((tex.id(), at.size())));
                }
                let bar = egui::Rect::from_min_size(
                    rect.min + egui::vec2(12.0, 12.0),
                    egui::vec2(360.0, 28.0),
                );
                ui.put(bar, |ui: &mut Ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Fermer").clicked() {
                            close = true;
                        }
                        if ui.button("Ouvrir le fichier").clicked()
                            && served
                            && is_image_path(&path)
                        {
                            #[cfg(windows)]
                            let cmd = "explorer";
                            #[cfg(target_os = "macos")]
                            let cmd = "open";
                            #[cfg(all(not(windows), not(target_os = "macos")))]
                            let cmd = "xdg-open";
                            let _ = std::process::Command::new(cmd).arg(&path).spawn();
                        }
                    })
                    .response
                });
                close |= bg.clicked();
            });
        if close {
            self.open = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_sprites_zoom_by_whole_steps_and_big_images_shrink() {
        assert_eq!(fit(32.0, 32.0, 256.0), (256.0, 256.0));
        assert_eq!(fit(48.0, 16.0, 256.0), (240.0, 80.0));
        assert_eq!(fit(1024.0, 512.0, 256.0), (256.0, 128.0));
        assert_eq!(fit(0.0, 5.0, 256.0), (0.0, 0.0));
    }

    #[test]
    fn only_image_paths_reach_the_os() {
        assert!(is_image_path("D:\\a\\b.PNG"));
        assert!(!is_image_path("D:\\a\\run.exe"));
        assert!(!is_image_path("png"));
    }
}
