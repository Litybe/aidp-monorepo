/// The kind a generated note declares in its `aidp:` frontmatter key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKind {
    Dashboard,
    Repo,
    Feature,
    Run,
    Stage,
    Flow,
}

impl NoteKind {
    /// Parses the frontmatter value; `None` for any other kind (knowledge notes included).
    pub fn parse(value: &str) -> Option<NoteKind> {
        match value {
            "dashboard" => Some(NoteKind::Dashboard),
            "repo" => Some(NoteKind::Repo),
            "feature" => Some(NoteKind::Feature),
            "run" => Some(NoteKind::Run),
            "stage" => Some(NoteKind::Stage),
            "flow" => Some(NoteKind::Flow),
            _ => None,
        }
    }
}
