//! Lazy image cache: bytes are fetched (worker) and decoded only when a page asks for the image;
//! decoded textures are kept under a byte budget, least recently used first out.
use crate::api::client::ApiError;
use crate::api::jobs::{typed, Done, Jobs};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const PREFIX: &str = "img:";
/// Larger images are downscaled so memory stays bounded and textures fit the GPU.
const MAX_SIDE: u32 = 2048;
pub const DEFAULT_BUDGET: usize = 48 * 1024 * 1024;

enum Slot {
    Loading,
    Failed,
    Ready {
        tex: TextureHandle,
        bytes: usize,
        used: u64,
        /// egui pass in which it was last drawn (or finished); never evicted for 2 passes.
        frame: u64,
    },
}

pub struct ImageCache {
    jobs: Rc<Jobs>,
    ctx: Context,
    budget: usize,
    bytes: usize,
    tick: u64,
    map: HashMap<String, Slot>,
    /// Paths drawn pixelated (nearest-neighbour), see `get_nearest`.
    nearest: HashSet<String>,
}

impl ImageCache {
    pub fn new(jobs: Rc<Jobs>, ctx: Context) -> Self {
        ImageCache {
            jobs,
            ctx,
            budget: DEFAULT_BUDGET,
            bytes: 0,
            tick: 0,
            map: HashMap::new(),
            nearest: HashSet::new(),
        }
    }

    /// Like `get`, for pixel art: the texture is sampled nearest-neighbour (crisp pixels when scaled).
    pub fn get_nearest(&mut self, path: &str) -> Option<TextureHandle> {
        if !self.nearest.contains(path) {
            self.nearest.insert(path.into());
        }
        self.get(path)
    }

    /// Texture of `GET /api<path>` when decoded; starts the fetch on first ask. Show a placeholder on `None`.
    pub fn get(&mut self, path: &str) -> Option<TextureHandle> {
        self.tick += 1;
        let now = self.ctx.cumulative_pass_nr();
        match self.map.get_mut(path) {
            Some(Slot::Ready {
                tex, used, frame, ..
            }) => {
                *used = self.tick;
                *frame = now;
                Some(tex.clone())
            }
            Some(_) => None,
            None => {
                self.map.insert(path.into(), Slot::Loading);
                let p = path.to_string();
                self.jobs
                    .request(format!("{PREFIX}{path}"), move |c| typed(c.get_bytes(&p)));
                None
            }
        }
    }

    pub fn failed(&self, path: &str) -> bool {
        matches!(self.map.get(path), Some(Slot::Failed))
    }

    /// A finished fetch (UI thread): decode, store, evict.
    pub fn finish(&mut self, done: Done) {
        let Some(path) = done.key.strip_prefix(PREFIX) else {
            return;
        };
        let slot = match done
            .result
            .map_err(|_: ApiError| ())
            .and_then(|p| p.downcast::<Vec<u8>>().map_err(|_| ()))
            .and_then(|b| decode(&b))
        {
            Ok(img) => {
                let bytes = img.pixels.len() * 4;
                self.bytes += bytes;
                self.tick += 1;
                Slot::Ready {
                    tex: self.ctx.load_texture(
                        path,
                        img,
                        if self.nearest.contains(path) {
                            TextureOptions::NEAREST
                        } else {
                            TextureOptions::LINEAR
                        },
                    ),
                    bytes,
                    used: self.tick,
                    frame: self.ctx.cumulative_pass_nr(),
                }
            }
            Err(()) => Slot::Failed,
        };
        self.map.insert(path.into(), slot);
        self.evict();
    }

    fn evict(&mut self) {
        let now = self.ctx.cumulative_pass_nr();
        while self.bytes > self.budget {
            let oldest = self
                .map
                .iter()
                .filter_map(|(k, s)| {
                    if let Slot::Ready { used, frame, .. } = s {
                        (frame.saturating_add(1) < now).then_some((*used, k.clone()))
                    } else {
                        None
                    }
                })
                .min();
            let Some((_, k)) = oldest else { break };
            self.nearest.remove(&k);
            if let Some(Slot::Ready { bytes, .. }) = self.map.remove(&k) {
                self.bytes -= bytes;
            }
        }
    }
}

pub fn decode(raw: &[u8]) -> Result<ColorImage, ()> {
    let mut img = image::load_from_memory(raw).map_err(|_| ())?;
    if img.width().max(img.height()) > MAX_SIDE {
        img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    let img = img.to_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::client::Client;

    fn png(w: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(w, w)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn lru_by_bytes() {
        let ctx = Context::default();
        let jobs = Rc::new(Jobs::new(
            Client::new("http://127.0.0.1:1", None),
            ctx.clone(),
        ));
        let mut c = ImageCache::new(jobs, ctx);
        c.budget = 2 * 32 * 32 * 4 + 10; // two 32x32 images fit
        let tick = |c: &ImageCache| {
            for _ in 0..2 {
                let _ = c.ctx.run(Default::default(), |_| {});
            }
        };
        for name in ["a", "b"] {
            c.map.insert(name.into(), Slot::Loading);
            c.finish(Done {
                key: format!("{PREFIX}{name}"),
                result: typed(Ok(png(32))),
            });
        }
        tick(&c);
        assert!(c.get("a").is_some()); // a becomes more recent than b
        c.map.insert("c".into(), Slot::Loading);
        c.finish(Done {
            key: format!("{PREFIX}c"),
            result: typed(Ok(png(32))),
        });
        assert!(c.get("b").is_none(), "least recently used evicted");
        assert!(c.get("a").is_some() && c.get("c").is_some());
        assert!(c.bytes <= c.budget);
        c.finish(Done {
            key: format!("{PREFIX}bad"),
            result: typed(Ok(vec![1u8, 2, 3])),
        });
        assert!(c.failed("bad"));
    }

    #[test]
    fn just_used_image_survives_budget() {
        let ctx = Context::default();
        let jobs = Rc::new(Jobs::new(
            Client::new("http://127.0.0.1:1", None),
            ctx.clone(),
        ));
        let mut c = ImageCache::new(jobs, ctx);
        c.budget = 1; // smaller than any image
        c.map.insert("a".into(), Slot::Loading);
        c.finish(Done {
            key: format!("{PREFIX}a"),
            result: typed(Ok(png(32))),
        });
        assert!(c.get("a").is_some(), "drawn this frame, not evicted");
    }

    #[test]
    fn decode_downscales() {
        let img = decode(&png(MAX_SIDE + 100)).unwrap();
        assert_eq!(img.size, [MAX_SIDE as usize; 2]);
    }
}
