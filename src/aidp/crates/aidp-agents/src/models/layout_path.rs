use super::enums::layout_base::LayoutBase;
use std::path::{Path, PathBuf};

/// A file or folder a provider keeps under one of the user folders, as its path segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutPath {
    pub base: LayoutBase,
    pub parts: &'static [&'static str],
}

impl LayoutPath {
    pub fn under(&self, root: &Path) -> PathBuf {
        self.parts
            .iter()
            .fold(root.to_path_buf(), |path, part| path.join(part))
    }

    /// The path under the folder of its base; `None` when that folder is not given.
    pub fn resolve(&self, home: Option<&Path>, local_app_data: Option<&Path>) -> Option<PathBuf> {
        let root = match self.base {
            LayoutBase::Home => home,
            LayoutBase::LocalAppData => local_app_data,
        };
        root.map(|root| self.under(root))
    }
}
