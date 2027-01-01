//! Reader of the graphify code graph (`graphify-out/graph.json`).

use crate::code_graph::check_index_size;
use crate::error::MemoryError;
use crate::models::constants::paths::GRAPH_FILE;
use crate::models::enums::{graph_edge_kind::GraphEdgeKind, graph_source_kind::GraphSourceKind};
use aidp_util::paths::to_forward_slashes;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

const FOLLOWED_RELATIONS: &[GraphEdgeKind] = &[
    GraphEdgeKind::Calls,
    GraphEdgeKind::Inherits,
    GraphEdgeKind::Implements,
    GraphEdgeKind::References,
];
const LINE_PREFIX: char = 'L';

#[derive(Deserialize)]
pub(crate) struct RawGraph {
    #[serde(default)]
    pub(crate) nodes: Vec<RawNode>,
    #[serde(default)]
    pub(crate) links: Vec<RawLink>,
}

#[derive(Deserialize)]
pub(crate) struct RawNode {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) label: String,
    #[serde(default)]
    source_file: Option<String>,
    #[serde(default)]
    source_location: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct RawLink {
    pub(crate) source: String,
    pub(crate) target: String,
    #[serde(default)]
    pub(crate) relation: String,
}

impl RawNode {
    /// Label without the method dot and call parentheses graphify writes.
    pub(crate) fn name(&self) -> &str {
        self.label.trim_start_matches('.').trim_end_matches("()")
    }

    /// File with `/` separators and line of a located node.
    pub(crate) fn location(&self) -> Option<(String, u32)> {
        let (file, location) = self
            .source_file
            .as_ref()
            .zip(self.source_location.as_ref())?;
        let line = location.trim_start_matches(LINE_PREFIX).parse().ok()?;
        Some((to_forward_slashes(file), line))
    }
}

/// A symbol of the graph with its location in the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub label: String,
    pub file: String,
    pub line: u32,
}

/// Symbols and their call, inheritance and reference neighbours.
#[derive(Debug, Default)]
pub struct CodeGraph {
    symbols: Vec<Option<Symbol>>,
    neighbours: Vec<Vec<usize>>,
    by_file: HashMap<String, Vec<usize>>,
    by_label: HashMap<String, Vec<usize>>,
}

impl CodeGraph {
    /// Loads the graph of a project, `None` when absent or unreadable.
    pub fn load(project_root: &Path) -> Option<CodeGraph> {
        let path = project_root.join(GRAPH_FILE);
        let content = std::fs::metadata(&path)
            .map_err(MemoryError::from)
            .and_then(|metadata| check_index_size(GraphSourceKind::Graphify, metadata.len()))
            .and_then(|()| Ok(std::fs::read_to_string(&path)?));
        match content {
            Ok(content) => Self::parse(&content),
            Err(MemoryError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "code graph not read");
                None
            }
        }
    }

    /// Parses a graph document.
    pub fn parse(content: &str) -> Option<CodeGraph> {
        let raw: RawGraph = serde_json::from_str(content).ok()?;
        let mut graph = CodeGraph::default();
        let mut index_of: HashMap<&str, usize> = HashMap::new();
        for node in &raw.nodes {
            let position = graph.symbols.len();
            index_of.insert(node.id.as_str(), position);
            let symbol = node.location().map(|(file, line)| Symbol {
                label: node.label.clone(),
                file,
                line,
            });
            if let Some(symbol) = &symbol {
                graph
                    .by_file
                    .entry(symbol.file.clone())
                    .or_default()
                    .push(position);
                graph
                    .by_label
                    .entry(crate::text::fold(node.name()))
                    .or_default()
                    .push(position);
            }
            graph.symbols.push(symbol);
            graph.neighbours.push(Vec::new());
        }
        for link in &raw.links {
            if !GraphEdgeKind::from_label(&link.relation)
                .is_some_and(|kind| FOLLOWED_RELATIONS.contains(&kind))
            {
                continue;
            }
            if let (Some(&from), Some(&to)) = (
                index_of.get(link.source.as_str()),
                index_of.get(link.target.as_str()),
            ) {
                graph.neighbours[from].push(to);
                graph.neighbours[to].push(from);
            }
        }
        Some(graph)
    }

    /// Symbols defined in `file` within the inclusive line range.
    pub fn symbols_in(&self, file: &str, line_start: u32, line_end: u32) -> Vec<usize> {
        self.by_file.get(file).map_or_else(Vec::new, |positions| {
            positions
                .iter()
                .copied()
                .filter(|&position| {
                    self.symbol(position)
                        .is_some_and(|symbol| symbol.line >= line_start && symbol.line <= line_end)
                })
                .collect()
        })
    }

    /// Symbols whose folded label equals `term`.
    pub fn symbols_named(&self, term: &str) -> Vec<usize> {
        self.by_label.get(term).cloned().unwrap_or_default()
    }

    /// Located neighbours of a symbol.
    pub fn neighbours_of(&self, position: usize) -> Vec<usize> {
        self.neighbours
            .get(position)
            .map(|list| {
                list.iter()
                    .copied()
                    .filter(|&other| self.symbol(other).is_some())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The located symbol at a position.
    pub fn symbol(&self, position: usize) -> Option<&Symbol> {
        self.symbols.get(position).and_then(Option::as_ref)
    }
}

#[cfg(test)]
#[path = "../tests/unit/graph_tests.rs"]
mod tests;
