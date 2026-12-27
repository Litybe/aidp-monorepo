//! Decoder of SCIP indexes: the protobuf wire format, turned into code graph nodes and edges.

use crate::error::{MemoryError, Result};
use crate::models::code_edge::CodeEdge;
use crate::models::code_graph_data::CodeGraphData;
use crate::models::code_node::CodeNode;
use crate::models::constants::code_graph::UNKNOWN_KIND;
use crate::models::constants::paths::{BACKSLASH, SEPARATOR};
use crate::models::constants::scip::*;
use crate::models::enums::GraphEdgeKind;
use crate::models::scip_document::ScipDocument;
use crate::models::scip_occurrence::ScipOccurrence;
use crate::models::scip_symbol::ScipSymbol;
use crate::models::wire_field::WireField;
use std::collections::{HashMap, HashSet};

const TRUNCATED: &str = "invalid SCIP index: truncated or malformed protobuf";

/// Decodes an `Index` message into the graph of its global symbols.
pub fn decode(bytes: &[u8]) -> Result<CodeGraphData> {
    let mut documents = Vec::new();
    for field in fields(bytes)? {
        if field.number == INDEX_DOCUMENTS {
            documents.push(document(field.bytes)?);
        }
    }
    Ok(build(&documents))
}

fn malformed() -> MemoryError {
    MemoryError::Invalid(TRUNCATED.to_string())
}

fn varint(bytes: &[u8], position: &mut usize) -> Result<u64> {
    let mut value = 0;
    for shift in (0..u64::BITS).step_by(7) {
        let byte = *bytes.get(*position).ok_or_else(malformed)?;
        *position += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(malformed())
}

fn take<'a>(bytes: &'a [u8], position: &mut usize, length: u64) -> Result<&'a [u8]> {
    let length = usize::try_from(length).map_err(|_| malformed())?;
    let end = position.checked_add(length).ok_or_else(malformed)?;
    let slice = bytes.get(*position..end).ok_or_else(malformed)?;
    *position = end;
    Ok(slice)
}

fn fields(bytes: &[u8]) -> Result<Vec<WireField<'_>>> {
    let mut position = 0;
    let mut found = Vec::new();
    while position < bytes.len() {
        let tag = varint(bytes, &mut position)?;
        let mut field = WireField {
            number: tag >> 3,
            wire_type: tag & 0x7,
            varint: 0,
            bytes: &[],
        };
        match field.wire_type {
            WIRE_VARINT => field.varint = varint(bytes, &mut position)?,
            WIRE_FIXED64 => field.bytes = take(bytes, &mut position, 8)?,
            WIRE_LENGTH => {
                let length = varint(bytes, &mut position)?;
                field.bytes = take(bytes, &mut position, length)?;
            }
            WIRE_FIXED32 => field.bytes = take(bytes, &mut position, 4)?,
            _ => return Err(malformed()),
        }
        found.push(field);
    }
    Ok(found)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn document(bytes: &[u8]) -> Result<ScipDocument> {
    let mut document = ScipDocument::default();
    for field in fields(bytes)? {
        match field.number {
            DOCUMENT_PATH => {
                document.relative_path =
                    text(field.bytes).replace(BACKSLASH, &SEPARATOR.to_string());
            }
            DOCUMENT_OCCURRENCES => document.occurrences.push(occurrence(field.bytes)?),
            DOCUMENT_SYMBOLS => document.symbols.push(symbol_information(field.bytes)?),
            _ => {}
        }
    }
    Ok(document)
}

fn symbol_information(bytes: &[u8]) -> Result<ScipSymbol> {
    let mut symbol = ScipSymbol::default();
    for field in fields(bytes)? {
        match field.number {
            SYMBOL_NAME => symbol.symbol = text(field.bytes),
            SYMBOL_RELATIONSHIPS => relationship(field.bytes, &mut symbol.relationships)?,
            SYMBOL_KIND => symbol.kind = field.varint,
            SYMBOL_DISPLAY_NAME => symbol.display_name = text(field.bytes),
            SYMBOL_SIGNATURE => {
                for inner in fields(field.bytes)? {
                    if inner.number == DOCUMENT_TEXT {
                        let words = text(inner.bytes);
                        symbol.signature = words.split_whitespace().collect::<Vec<_>>().join(" ");
                    }
                }
            }
            _ => {}
        }
    }
    Ok(symbol)
}

fn relationship(bytes: &[u8], found: &mut Vec<(String, GraphEdgeKind)>) -> Result<()> {
    let mut target = String::new();
    let mut kinds = Vec::new();
    for field in fields(bytes)? {
        let set = field.varint != 0;
        match field.number {
            RELATIONSHIP_SYMBOL => target = text(field.bytes),
            RELATIONSHIP_IS_REFERENCE | RELATIONSHIP_IS_TYPE_DEFINITION if set => {
                kinds.push(GraphEdgeKind::References);
            }
            RELATIONSHIP_IS_IMPLEMENTATION if set => kinds.push(GraphEdgeKind::Implements),
            RELATIONSHIP_IS_DEFINITION if set => kinds.push(GraphEdgeKind::Defines),
            _ => {}
        }
    }
    found.extend(kinds.into_iter().map(|kind| (target.clone(), kind)));
    Ok(())
}

fn occurrence(bytes: &[u8]) -> Result<ScipOccurrence> {
    let mut occurrence = ScipOccurrence::default();
    let mut range = Vec::new();
    let mut enclosing = Vec::new();
    for field in fields(bytes)? {
        match field.number {
            OCCURRENCE_RANGE => integers(&field, &mut range)?,
            OCCURRENCE_SYMBOL => occurrence.symbol = text(field.bytes),
            OCCURRENCE_ROLES => occurrence.definition = field.varint & DEFINITION_ROLE != 0,
            OCCURRENCE_ENCLOSING_RANGE => integers(&field, &mut enclosing)?,
            OCCURRENCE_SINGLE_LINE_RANGE => {
                occurrence.lines = Some(typed_lines(field.bytes, false)?);
            }
            OCCURRENCE_MULTI_LINE_RANGE => {
                occurrence.lines = Some(typed_lines(field.bytes, true)?);
            }
            OCCURRENCE_SINGLE_LINE_ENCLOSING => {
                occurrence.enclosing = Some(typed_lines(field.bytes, false)?);
            }
            OCCURRENCE_MULTI_LINE_ENCLOSING => {
                occurrence.enclosing = Some(typed_lines(field.bytes, true)?);
            }
            _ => {}
        }
    }
    occurrence.lines = occurrence.lines.or_else(|| legacy_lines(&range));
    occurrence.enclosing = occurrence.enclosing.or_else(|| legacy_lines(&enclosing));
    Ok(occurrence)
}

/// A repeated int32, packed or not.
fn integers(field: &WireField<'_>, values: &mut Vec<u64>) -> Result<()> {
    if field.wire_type == WIRE_VARINT {
        values.push(field.varint);
        return Ok(());
    }
    let mut position = 0;
    while position < field.bytes.len() {
        values.push(varint(field.bytes, &mut position)?);
    }
    Ok(())
}

/// 0-based protobuf line to 1-based line.
fn one_based(line: u64) -> u32 {
    u32::try_from(line).map_or(1, |line| line.saturating_add(1))
}

fn legacy_lines(range: &[u64]) -> Option<(u32, u32)> {
    match *range {
        [line, _, _] => Some((one_based(line), one_based(line))),
        [start, _, end, _] => Some((one_based(start), one_based(end))),
        _ => None,
    }
}

fn typed_lines(bytes: &[u8], multi_line: bool) -> Result<(u32, u32)> {
    let (mut start, mut end) = (0, 0);
    for field in fields(bytes)? {
        match field.number {
            RANGE_START_LINE => start = field.varint,
            RANGE_END_LINE => end = field.varint,
            _ => {}
        }
    }
    let end = if multi_line { end } else { start };
    Ok((one_based(start), one_based(end)))
}

fn is_global(symbol: &str) -> bool {
    !symbol.is_empty() && !symbol.starts_with(LOCAL_PREFIX)
}

fn is_parameter(symbol: &str) -> bool {
    symbol.ends_with(PARAMETER_ENDINGS)
}

/// Name carried by the last descriptor of a symbol.
fn descriptor_name(symbol: &str) -> &str {
    let mut rest = symbol;
    if let Some(method) = symbol.strip_suffix(METHOD_ENDING) {
        rest = method.rsplit_once('(').map_or(method, |(name, _)| name);
    } else if let Some(trimmed) = symbol.strip_suffix(DESCRIPTOR_DELIMITERS) {
        rest = trimmed;
    }
    if let Some(quoted) = rest.strip_suffix(NAME_QUOTE) {
        return quoted.rsplit(NAME_QUOTE).next().unwrap_or(quoted);
    }
    rest.rsplit(DESCRIPTOR_DELIMITERS).next().unwrap_or(rest)
}

fn kind_name(symbol: &str, kind: u64) -> &'static str {
    SYMBOL_KINDS
        .iter()
        .find(|(value, _)| *value == kind)
        .map(|(_, name)| *name)
        .or_else(|| {
            ENDING_KINDS
                .iter()
                .find(|(ending, _)| symbol.ends_with(ending))
                .map(|(_, name)| *name)
        })
        .unwrap_or(UNKNOWN_KIND)
}

fn build(documents: &[ScipDocument]) -> CodeGraphData {
    let information: HashMap<&str, &ScipSymbol> = documents
        .iter()
        .flat_map(|document| &document.symbols)
        .map(|symbol| (symbol.symbol.as_str(), symbol))
        .collect();
    let mut graph = CodeGraphData::default();
    let mut kinds: HashMap<&str, &str> = HashMap::new();
    let mut edges: HashSet<(&str, &str, GraphEdgeKind)> = HashSet::new();
    let mut references: Vec<(&str, &str)> = Vec::new();
    for document in documents {
        let mut definitions: Vec<(&str, u32, u32)> = Vec::new();
        for occurrence in &document.occurrences {
            let symbol = occurrence.symbol.as_str();
            let Some((mut start, mut end)) = occurrence.lines else {
                continue;
            };
            if !occurrence.definition || !is_global(symbol) || is_parameter(symbol) {
                continue;
            }
            if let Some((first, last)) = occurrence.enclosing {
                start = start.min(first);
                end = end.max(last);
            }
            definitions.push((symbol, start, end));
            if kinds.contains_key(symbol) {
                continue;
            }
            let details = information.get(symbol);
            let kind = kind_name(symbol, details.map_or(0, |details| details.kind));
            kinds.insert(symbol, kind);
            let name = details
                .map(|details| details.display_name.as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| descriptor_name(symbol));
            graph.nodes.push(CodeNode {
                id: symbol.to_string(),
                name: name.to_string(),
                kind: kind.to_string(),
                file_path: document.relative_path.clone(),
                start_line: start,
                end_line: end,
                signature: details.map_or_else(String::new, |details| details.signature.clone()),
            });
        }
        for occurrence in &document.occurrences {
            let Some((line, _)) = occurrence.lines else {
                continue;
            };
            if occurrence.definition || !is_global(&occurrence.symbol) {
                continue;
            }
            let enclosing = definitions
                .iter()
                .filter(|(_, start, end)| (*start..=*end).contains(&line))
                .min_by_key(|(_, start, end)| end - start);
            if let Some((source, _, _)) = enclosing {
                references.push((*source, occurrence.symbol.as_str()));
            }
        }
    }
    edges.extend(
        references
            .into_iter()
            .map(|(source, target)| (source, target, GraphEdgeKind::References)),
    );
    for symbol in information.values() {
        for (target, kind) in &symbol.relationships {
            let inherits = *kind == GraphEdgeKind::Implements
                && kinds.get(target.as_str()) == Some(&CLASS_KIND);
            let kind = if inherits {
                GraphEdgeKind::Inherits
            } else {
                *kind
            };
            edges.insert((symbol.symbol.as_str(), target.as_str(), kind));
        }
    }
    graph.edges = edges
        .into_iter()
        .filter(|(source, target, _)| {
            source != target && kinds.contains_key(source) && kinds.contains_key(target)
        })
        .map(|(source, target, kind)| CodeEdge {
            source_id: source.to_string(),
            target_id: target.to_string(),
            kind,
        })
        .collect();
    graph
}

#[cfg(test)]
#[path = "../tests/unit/scip_tests.rs"]
mod tests;
