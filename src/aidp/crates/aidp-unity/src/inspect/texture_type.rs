/// The `textureType` values of a texture importer the inspections look for.
#[derive(Debug, Clone, Copy)]
pub(super) enum TextureType {
    NormalMap = 1,
    Sprite = 8,
}

impl TextureType {
    pub(super) fn is(self, value: Option<i64>) -> bool {
        value == Some(self as i64)
    }
}
