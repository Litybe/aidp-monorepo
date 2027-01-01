/// Why a text is not a ticket note.
#[derive(Debug, thiserror::Error)]
pub enum NoteError {
    #[error(
        "not an aidp ticket note: expected a frontmatter opened and closed by a `---` delimiter"
    )]
    NoFrontmatter,
    #[error("failed to parse ticket frontmatter as YAML")]
    Yaml(#[source] serde_yaml::Error),
    #[error("not an aidp ticket note: frontmatter must be a YAML mapping, found {0}")]
    NotMapping(&'static str),
    #[error("not an aidp ticket note: `aidp:` is `{0}`, expected `ticket`")]
    WrongMarker(String),
    #[error("not an aidp ticket note: missing the `aidp: ticket` frontmatter key")]
    MissingMarker,
    #[error("failed to deserialize ticket fields from frontmatter")]
    Fields(#[source] serde_yaml::Error),
}
