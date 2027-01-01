use super::kinds::{AUDIO_EXTS, TEXTURE_EXTS};

/// What the health, sprite and audio inspections tell apart by extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssetKind {
    Texture,
    Audio,
    Prefab,
    Material,
    Other,
}

impl AssetKind {
    /// `ext` in lower case, without its dot.
    pub(super) fn from_extension(ext: &str) -> Self {
        match ext {
            _ if TEXTURE_EXTS.contains(&ext) => AssetKind::Texture,
            _ if AUDIO_EXTS.contains(&ext) => AssetKind::Audio,
            "prefab" => AssetKind::Prefab,
            "mat" => AssetKind::Material,
            _ => AssetKind::Other,
        }
    }
}
