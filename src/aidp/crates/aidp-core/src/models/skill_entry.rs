use std::path::PathBuf;

/// One installed skill: its directory name and its manifest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SkillEntry {
    pub name: String,
    pub path: PathBuf,
}
