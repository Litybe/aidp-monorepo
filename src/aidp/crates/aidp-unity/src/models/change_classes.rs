/// Tracked changes sorted by what the sync does with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeClasses {
    pub metas: Vec<String>,
    pub discard: Vec<String>,
    pub other: Vec<String>,
}
