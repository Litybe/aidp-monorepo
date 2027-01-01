//! Lists `Assets/` and the package folders, and reads again only the files that changed since the last call.

use super::{skipped, ProjectIndex, ASSETS_DIR, EXTERNAL_DIRS};
use crate::error::UnityError;
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use walkdir::{DirEntry, WalkDir};

/// What tells a changed file from an unchanged one.
pub(super) type Stamp = (u64, Option<SystemTime>);

#[derive(Hash)]
pub(super) struct Entry {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub is_dir: bool,
    pub is_symlink: bool,
}

impl Entry {
    fn of(entry: &DirEntry) -> Option<Self> {
        let meta = entry.metadata().ok()?;
        Some(Self {
            path: entry.path().to_path_buf(),
            stamp: (meta.len(), meta.modified().ok()),
            is_dir: meta.is_dir(),
            is_symlink: entry.path_is_symlink(),
        })
    }

    pub(super) fn is_file(&self) -> bool {
        !self.is_dir && !self.is_symlink
    }
}

pub(super) struct Listing {
    pub assets: Vec<Entry>,
    pub external: Vec<Entry>,
}

impl Listing {
    pub(super) fn read(project_root: &Path) -> Result<Self, UnityError> {
        let assets_root = project_root.join(ASSETS_DIR);
        if !assets_root.is_dir() {
            return Err(UnityError::InvalidValue {
                name: "project",
                value: format!("no Assets folder in {}", project_root.display()),
            });
        }
        let visible = |e: &DirEntry| !skipped(&e.file_name().to_string_lossy());
        let assets = walk(&assets_root, visible);
        let external = EXTERNAL_DIRS
            .iter()
            .flat_map(|dir| walk(&project_root.join(dir), |_| true))
            .collect();
        Ok(Self { assets, external })
    }

    fn signature(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.assets.hash(&mut hasher);
        self.external.hash(&mut hasher);
        hasher.finish()
    }
}

/// Every entry under `dir` in walk order, the sub-folders walked in parallel.
fn walk(dir: &Path, keep: impl Fn(&DirEntry) -> bool + Sync) -> Vec<Entry> {
    let children: Vec<DirEntry> = WalkDir::new(dir)
        .min_depth(1)
        .max_depth(1)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| keep(e))
        .collect();
    let trees: Vec<Vec<Entry>> = children
        .par_iter()
        .map(|child| {
            if child.path_is_symlink() {
                return Entry::of(child).into_iter().collect();
            }
            WalkDir::new(child.path())
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| keep(e))
                .filter_map(Result::ok)
                .filter_map(|e| Entry::of(&e))
                .collect()
        })
        .collect();
    trees.into_iter().flatten().collect()
}

/// The parsed content of each file, kept while its stamp does not change.
pub(super) struct Parsed<T>(HashMap<PathBuf, (Stamp, T)>);

impl<T> Default for Parsed<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<T: Clone + Send + Sync> Parsed<T> {
    /// One value per file of `files`, `read` only for the new and changed ones.
    pub(super) fn refresh(&mut self, files: &[&Entry], read: impl Fn(&Path) -> T + Sync) -> Vec<T> {
        let known = &self.0;
        let values: Vec<T> = files
            .par_iter()
            .map(|file| match known.get(&file.path) {
                Some((stamp, value)) if *stamp == file.stamp => value.clone(),
                _ => read(&file.path),
            })
            .collect();
        self.0 = files
            .iter()
            .zip(&values)
            .map(|(file, value)| (file.path.clone(), (file.stamp, value.clone())))
            .collect();
        values
    }
}

/// The index of one project, rebuilt from what changed since the last [`IndexCache::load`].
#[derive(Default)]
pub struct IndexCache {
    signature: u64,
    index: Option<Arc<ProjectIndex>>,
    files: super::ParsedFiles,
}

impl IndexCache {
    /// The same `Arc` while no file under `Assets/` or the package folders changed.
    pub fn load(&mut self, project_root: &Path) -> Result<Arc<ProjectIndex>, UnityError> {
        let listing = Listing::read(project_root)?;
        let signature = listing.signature();
        if let Some(index) = self.index.as_ref().filter(|_| signature == self.signature) {
            return Ok(Arc::clone(index));
        }
        let index = Arc::new(ProjectIndex::assemble(
            project_root,
            &listing,
            &mut self.files,
        ));
        self.signature = signature;
        self.index = Some(Arc::clone(&index));
        Ok(index)
    }
}
