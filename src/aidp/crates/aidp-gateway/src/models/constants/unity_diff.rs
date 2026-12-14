//! Paths, extensions and markers the Unity diff alerts look for.

pub const ASSETS_PREFIX: &str = "Assets/";
pub const META_SUFFIX: &str = ".meta";
pub const GUID_LINE_PREFIX: &str = "guid: ";
pub const CONFLICT_OURS_MARKER: &str = "<<<<<<<";
pub const CONFLICT_THEIRS_MARKER: &str = ">>>>>>>";
pub const YAML_EXTENSIONS: &[&str] = &["unity", "prefab", "asset", "meta"];
pub const ADDED_STATUSES: &[&str] = &["A", "??", "added"];
pub const DELETED_STATUSES: &[&str] = &["D", "removed"];
pub const RENAMED_STATUSES: &[&str] = &["R", "renamed"];
