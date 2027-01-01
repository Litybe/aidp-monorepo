use crate::chunking::Piece;

/// A passage cut from one file, before it gets an id and a hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChunk {
    pub title: String,
    pub text: String,
    pub line_start: usize,
    pub line_end: usize,
    /// `section`, `type`, `members`, `method` or `text`.
    pub kind: &'static str,
    /// Qualified symbol name for code chunks.
    pub symbol: Option<String>,
}

impl RawChunk {
    /// The chunk of a packed piece; `symbol` names the code it comes from.
    pub fn from_piece(piece: Piece, title: &str, kind: &'static str, symbol: Option<&str>) -> Self {
        Self {
            title: title.to_string(),
            text: piece.text,
            line_start: piece.line_start,
            line_end: piece.line_end,
            kind,
            symbol: symbol.map(str::to_string),
        }
    }
}
