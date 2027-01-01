use crate::chunking::Piece;
use crate::models::enums::chunk_kind::ChunkKind;

/// A passage cut from one file, before it gets an id and a hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChunk {
    pub title: String,
    pub text: String,
    pub line_start: usize,
    pub line_end: usize,
    pub kind: ChunkKind,
    /// Qualified symbol name for code chunks.
    pub symbol: Option<String>,
}

impl RawChunk {
    /// The chunk of a packed piece; `symbol` names the code it comes from.
    pub fn from_piece(piece: Piece, title: &str, kind: ChunkKind, symbol: Option<&str>) -> Self {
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
