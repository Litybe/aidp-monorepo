//! Code graph stored in SQLite: import of SCIP or graphify files and structural queries.

use crate::error::{MemoryError, Result};
use crate::files::{mtime_secs, upsert_file};
use crate::graph::RawGraph;
use crate::models::code_edge::CodeEdge;
use crate::models::code_graph_data::CodeGraphData;
use crate::models::code_node::CodeNode;
use crate::models::constants::code_graph::{
    GRAPH_FILES_SOURCE, MAX_DEPTH, MAX_INDEX_FILE_BYTES, MAX_LIMIT, MAX_PATH_VISITS,
    SCIP_CANDIDATES, UNKNOWN_KIND,
};
use crate::models::constants::paths::GRAPH_FILE;
use crate::models::enums::{
    graph_action::GraphAction, graph_edge_kind::GraphEdgeKind, graph_source_kind::GraphSourceKind,
};
use crate::models::graph_import_report::GraphImportReport;
use crate::models::graph_query::GraphQuery;
use crate::models::graph_result::GraphResult;
use crate::models::project_ref::ProjectRef;
use crate::models::stored_file::StoredFile;
use crate::store::MemoryStore;
use crate::text::short_hash_bytes;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

const NODE_COLUMNS: &str = "id, name, kind, file_path, start_line, end_line, signature";
const INCOMING: &str = "SELECT source_id, target_id, kind FROM code_edges \
     WHERE project = ?1 AND target_id = ?2 ORDER BY source_id, kind";
const OUTGOING: &str = "SELECT source_id, target_id, kind FROM code_edges \
     WHERE project = ?1 AND source_id = ?2 ORDER BY target_id, kind";
const BLANK_SYMBOL: &str = "the symbol and the target of a query must not be blank";
const CALL_KINDS: &[GraphEdgeKind] = &[GraphEdgeKind::Calls, GraphEdgeKind::References];

/// Replaces the graph of `project` with the content of a SCIP index.
pub fn import_scip(store: &MemoryStore, project: &str, path: &Path) -> Result<GraphImportReport> {
    check_index_size(GraphSourceKind::Scip, std::fs::metadata(path)?.len())?;
    let data = parse(GraphSourceKind::Scip, &std::fs::read(path)?)?;
    replace(store, project, GraphSourceKind::Scip, &data, None)
}

pub(crate) fn check_index_size(source_kind: GraphSourceKind, size: u64) -> Result<()> {
    if size > MAX_INDEX_FILE_BYTES {
        let label = match source_kind {
            GraphSourceKind::Scip => "SCIP",
            GraphSourceKind::Graphify => "graphify",
        };
        return Err(MemoryError::Invalid(format!(
            "the {label} index is larger than {MAX_INDEX_FILE_BYTES} bytes"
        )));
    }
    Ok(())
}

/// Replaces the graph of `project` with the content of a graphify `graph.json`.
pub fn import_graphify(
    store: &MemoryStore,
    project: &str,
    path: &Path,
) -> Result<GraphImportReport> {
    check_index_size(GraphSourceKind::Graphify, std::fs::metadata(path)?.len())?;
    let data = parse(GraphSourceKind::Graphify, &std::fs::read(path)?)?;
    replace(store, project, GraphSourceKind::Graphify, &data, None)
}

/// Imports the graph file of a project when it changed; a SCIP index wins over graphify.
pub(crate) fn refresh(store: &MemoryStore, project: &ProjectRef, full: bool) -> Result<()> {
    let present = SCIP_CANDIDATES
        .iter()
        .filter(|candidate| project.root.join(candidate).is_file());
    for candidate in present {
        if import_changed(store, project, candidate, GraphSourceKind::Scip, full)? {
            return Ok(());
        }
    }
    if !project.root.join(GRAPH_FILE).is_file() || has_scip_graph(store, &project.key)? {
        return Ok(());
    }
    import_changed(store, project, GRAPH_FILE, GraphSourceKind::Graphify, full)?;
    Ok(())
}

/// False when the file is unusable: it is reported and never fails the indexing.
fn import_changed(
    store: &MemoryStore,
    project: &ProjectRef,
    relative: &str,
    source_kind: GraphSourceKind,
    full: bool,
) -> Result<bool> {
    let path = project.root.join(relative);
    let metadata = std::fs::metadata(&path)?;
    let mtime = mtime_secs(&metadata);
    let size = metadata.len() as i64;
    let previous = store.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT hash, mtime, size FROM files WHERE project = ?1 AND source = ?2 AND path = ?3",
                params![project.key, GRAPH_FILES_SOURCE, relative],
                |row| {
                    Ok(StoredFile {
                        hash: row.get(0)?,
                        mtime: row.get(1)?,
                        size: row.get(2)?,
                    })
                },
            )
            .optional()?)
    })?;
    let previous = previous.filter(|_| !full);
    if previous
        .as_ref()
        .is_some_and(|previous| previous.mtime == mtime && previous.size == size)
    {
        return Ok(true);
    }
    if let Err(error) = check_index_size(source_kind, metadata.len()) {
        tracing::warn!(path = %path.display(), %error, "code graph not imported");
        return Ok(false);
    }
    let bytes = std::fs::read(&path)?;
    let current = StoredFile {
        hash: short_hash_bytes(&bytes),
        mtime,
        size,
    };
    if previous.is_some_and(|previous| previous.hash == current.hash && previous.size == size) {
        store.write(|transaction| track(transaction, &project.key, relative, &current))?;
        return Ok(true);
    }
    let imported = parse(source_kind, &bytes).and_then(|data| {
        replace(
            store,
            &project.key,
            source_kind,
            &data,
            Some((relative, &current)),
        )
    });
    match imported {
        Ok(_) => Ok(true),
        Err(error @ (MemoryError::Invalid(_) | MemoryError::Json(_))) => {
            tracing::warn!(path = %path.display(), %error, "code graph not imported");
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn has_scip_graph(store: &MemoryStore, project: &str) -> Result<bool> {
    store.read(|connection| {
        Ok(connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM code_nodes WHERE project = ?1 AND source_kind = ?2)",
            params![project, GraphSourceKind::Scip.as_str()],
            |row| row.get(0),
        )?)
    })
}

fn track(connection: &Connection, project: &str, path: &str, file: &StoredFile) -> Result<()> {
    upsert_file(connection, project, GRAPH_FILES_SOURCE, path, file)
}

fn parse(source_kind: GraphSourceKind, bytes: &[u8]) -> Result<CodeGraphData> {
    let data = if source_kind == GraphSourceKind::Scip {
        crate::scip::decode(bytes)?
    } else {
        graphify_data(serde_json::from_slice(bytes)?)
    };
    if data.nodes.is_empty() {
        return Err(MemoryError::Invalid(format!(
            "the {source_kind} graph defines no symbol"
        )));
    }
    Ok(data)
}

fn graphify_data(raw: RawGraph) -> CodeGraphData {
    let nodes: Vec<CodeNode> = raw
        .nodes
        .into_iter()
        .filter_map(|node| {
            let (file_path, line) = node.location()?;
            Some(CodeNode {
                name: node.name().to_string(),
                id: node.id,
                kind: UNKNOWN_KIND.to_string(),
                file_path,
                start_line: line,
                end_line: line,
                signature: String::new(),
            })
        })
        .collect();
    let known: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    let edges = raw
        .links
        .into_iter()
        .filter(|link| known.contains(link.source.as_str()) && known.contains(link.target.as_str()))
        .filter_map(|link| {
            Some(CodeEdge {
                kind: GraphEdgeKind::parse(&link.relation).ok()?,
                source_id: link.source,
                target_id: link.target,
            })
        })
        .collect();
    CodeGraphData { nodes, edges }
}

fn replace(
    store: &MemoryStore,
    project: &str,
    source_kind: GraphSourceKind,
    data: &CodeGraphData,
    tracked: Option<(&str, &StoredFile)>,
) -> Result<GraphImportReport> {
    let files: HashSet<&str> = data
        .nodes
        .iter()
        .map(|node| node.file_path.as_str())
        .collect();
    store.write(|transaction| {
        transaction.execute("DELETE FROM code_nodes WHERE project = ?1", params![project])?;
        transaction.execute("DELETE FROM code_edges WHERE project = ?1", params![project])?;
        transaction.execute(
            "DELETE FROM files WHERE project = ?1 AND source = ?2",
            params![project, GRAPH_FILES_SOURCE],
        )?;
        let mut insert_node = transaction.prepare(
            "INSERT OR IGNORE INTO code_nodes (project, id, name, kind, file_path, start_line, end_line, signature, source_kind) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        let mut nodes = 0;
        for node in &data.nodes {
            nodes += insert_node.execute(params![
                project,
                node.id,
                node.name,
                node.kind,
                node.file_path,
                node.start_line,
                node.end_line,
                node.signature,
                source_kind.as_str(),
            ])?;
        }
        let mut insert_edge = transaction.prepare(
            "INSERT OR IGNORE INTO code_edges (project, source_id, target_id, kind) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let mut edges = 0;
        for edge in &data.edges {
            edges += insert_edge.execute(params![
                project,
                edge.source_id,
                edge.target_id,
                edge.kind.as_str()
            ])?;
        }
        if let Some((path, file)) = tracked {
            track(transaction, project, path, file)?;
        }
        Ok(GraphImportReport {
            source_kind: source_kind.as_str().to_string(),
            nodes,
            edges,
            files: files.len(),
        })
    })
}

/// Answers a structural question, bounded in depth and in number of nodes.
pub fn query(store: &MemoryStore, q: &GraphQuery) -> Result<GraphResult> {
    let depth = q.depth.clamp(1, MAX_DEPTH);
    let limit = q.limit.clamp(1, MAX_LIMIT);
    let blank = |name: &str| name.trim().is_empty();
    if blank(&q.symbol) || (q.action == GraphAction::Path && q.target.as_deref().is_some_and(blank))
    {
        return Err(MemoryError::Invalid(BLANK_SYMBOL.to_string()));
    }
    store.read(|connection| {
        let mut seeds = find(connection, &q.project, &q.symbol)?;
        let mut result = GraphResult {
            action: q.action,
            symbol: q.symbol.clone(),
            nodes: Vec::new(),
            edges: Vec::new(),
            paths: Vec::new(),
            truncated: false,
        };
        let walk = GraphWalk {
            connection,
            project: &q.project,
            depth,
            limit,
        };
        if q.action == GraphAction::Path {
            let target = q.target.as_deref().ok_or_else(|| {
                MemoryError::Invalid("a path query needs a target symbol".to_string())
            })?;
            let targets = find(connection, &q.project, target)?;
            let ends = PathEnds {
                seeds: &seeds,
                targets: &targets,
            };
            find_paths(&walk, &ends, &mut result)?;
            return Ok(result);
        }
        result.truncated = seeds.len() > limit;
        seeds.truncate(limit);
        result.nodes = seeds;
        let (statements, kinds, depth): (&[&str], &[GraphEdgeKind], usize) = match q.action {
            GraphAction::Callers => (&[INCOMING], CALL_KINDS, depth),
            GraphAction::Callees => (&[OUTGOING], CALL_KINDS, depth),
            GraphAction::Impact => (&[INCOMING], &GraphEdgeKind::ALL, depth),
            GraphAction::Symbol | GraphAction::Path => {
                (&[INCOMING, OUTGOING], &GraphEdgeKind::ALL, 1)
            }
        };
        expand(&GraphWalk { depth, ..walk }, statements, kinds, &mut result)?;
        Ok(result)
    })
}

fn node_from(row: &Row) -> rusqlite::Result<CodeNode> {
    Ok(CodeNode {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        file_path: row.get(3)?,
        start_line: row.get(4)?,
        end_line: row.get(5)?,
        signature: row.get(6)?,
    })
}

/// Nodes whose id is `symbol` or whose name equals it, ignoring case.
fn find(connection: &Connection, project: &str, symbol: &str) -> Result<Vec<CodeNode>> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {NODE_COLUMNS} FROM code_nodes WHERE project = ?1 AND (id = ?2 OR name = ?2 COLLATE NOCASE) \
         ORDER BY file_path, start_line, id"
    ))?;
    let nodes = statement
        .query_map(params![project, symbol], node_from)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if nodes.is_empty() {
        return Err(MemoryError::NotFound(format!(
            "no symbol `{symbol}` in the code graph of `{project}`"
        )));
    }
    Ok(nodes)
}

fn load_node(connection: &Connection, project: &str, id: &str) -> Result<Option<CodeNode>> {
    Ok(connection
        .prepare_cached(&format!(
            "SELECT {NODE_COLUMNS} FROM code_nodes WHERE project = ?1 AND id = ?2"
        ))?
        .query_row(params![project, id], node_from)
        .optional()?)
}

fn edges_of(
    connection: &Connection,
    project: &str,
    statement: &str,
    id: &str,
) -> Result<Vec<CodeEdge>> {
    let mut statement = connection.prepare_cached(statement)?;
    let rows = statement.query_map(params![project, id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut edges = Vec::new();
    for row in rows {
        let (source_id, target_id, kind) = row?;
        edges.push(CodeEdge {
            source_id,
            target_id,
            kind: GraphEdgeKind::parse(&kind)?,
        });
    }
    Ok(edges)
}

/// Where a walk of the graph reads, and how far and how large it may grow.
struct GraphWalk<'a> {
    connection: &'a Connection,
    project: &'a str,
    depth: usize,
    limit: usize,
}

/// The symbols a path query joins.
struct PathEnds<'a> {
    seeds: &'a [CodeNode],
    targets: &'a [CodeNode],
}

/// The edge each visited symbol was first reached by; `None` for a seed.
type Parents = HashMap<String, Option<CodeEdge>>;

/// Breadth-first walk from the nodes already in `result`.
fn expand(
    walk: &GraphWalk,
    statements: &[&str],
    kinds: &[GraphEdgeKind],
    result: &mut GraphResult,
) -> Result<()> {
    let mut included: HashSet<String> = result.nodes.iter().map(|node| node.id.clone()).collect();
    let mut frontier: Vec<String> = result.nodes.iter().map(|node| node.id.clone()).collect();
    let mut seen_edges: HashSet<(String, String, GraphEdgeKind)> = HashSet::new();
    for _ in 0..walk.depth {
        let mut next = Vec::new();
        for id in &frontier {
            for statement in statements {
                for edge in edges_of(walk.connection, walk.project, statement, id)? {
                    if !kinds.contains(&edge.kind) {
                        continue;
                    }
                    let other = if &edge.source_id == id {
                        &edge.target_id
                    } else {
                        &edge.source_id
                    };
                    if !included.contains(other) {
                        if result.nodes.len() >= walk.limit {
                            result.truncated = true;
                            continue;
                        }
                        let Some(node) = load_node(walk.connection, walk.project, other)? else {
                            continue;
                        };
                        included.insert(other.clone());
                        next.push(other.clone());
                        result.nodes.push(node);
                    }
                    let key = (edge.source_id.clone(), edge.target_id.clone(), edge.kind);
                    if seen_edges.insert(key) {
                        result.edges.push(edge);
                    }
                }
            }
        }
        frontier = next;
    }
    Ok(())
}

/// Shortest dependency chain from any seed to each target reached within the walk's depth.
fn find_paths(walk: &GraphWalk, ends: &PathEnds, result: &mut GraphResult) -> Result<()> {
    let (parents, mut reached) = search_targets(walk, ends, &mut result.truncated)?;
    result.truncated |= reached.len() > walk.limit;
    reached.truncate(walk.limit);
    add_paths(walk, &parents, reached, result)
}

/// The targets in the order the seeds reach them; sets `truncated` when the visit cap stops the search.
fn search_targets(
    walk: &GraphWalk,
    ends: &PathEnds,
    truncated: &mut bool,
) -> Result<(Parents, Vec<String>)> {
    let wanted: HashSet<&str> = ends.targets.iter().map(|node| node.id.as_str()).collect();
    let mut parents: Parents = ends
        .seeds
        .iter()
        .map(|node| (node.id.clone(), None))
        .collect();
    let mut frontier: Vec<String> = ends.seeds.iter().map(|node| node.id.clone()).collect();
    let mut reached: Vec<String> = frontier
        .iter()
        .filter(|id| wanted.contains(id.as_str()))
        .cloned()
        .collect();
    'bfs: for _ in 0..walk.depth {
        let mut next = Vec::new();
        for id in &frontier {
            for edge in edges_of(walk.connection, walk.project, OUTGOING, id)? {
                if parents.contains_key(&edge.target_id) {
                    continue;
                }
                if parents.len() >= MAX_PATH_VISITS {
                    *truncated = true;
                    break 'bfs;
                }
                let target = edge.target_id.clone();
                parents.insert(target.clone(), Some(edge));
                if wanted.contains(target.as_str()) {
                    reached.push(target.clone());
                }
                next.push(target);
            }
        }
        frontier = next;
    }
    Ok((parents, reached))
}

/// Adds the chain to each reached target whose symbols still fit the limit.
fn add_paths(
    walk: &GraphWalk,
    parents: &Parents,
    reached: Vec<String>,
    result: &mut GraphResult,
) -> Result<()> {
    let mut included = HashSet::new();
    for end in reached {
        let mut path = vec![end];
        let mut chain = Vec::new();
        while let Some(Some(edge)) = path.last().and_then(|id| parents.get(id)) {
            chain.push(edge);
            path.push(edge.source_id.clone());
        }
        path.reverse();
        let added = path.iter().filter(|id| !included.contains(*id)).count();
        if result.nodes.len() + added > walk.limit {
            result.truncated = true;
            continue;
        }
        for edge in chain {
            if !result.edges.contains(edge) {
                result.edges.push(edge.clone());
            }
        }
        for id in &path {
            if included.insert(id.clone()) {
                result
                    .nodes
                    .extend(load_node(walk.connection, walk.project, id)?);
            }
        }
        result.paths.push(path);
    }
    Ok(())
}

/// Compact text of a result: one line per symbol, then edges and paths, never source code.
pub fn format_skeleton(result: &GraphResult) -> String {
    let names: HashMap<&str, &str> = result
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node.name.as_str()))
        .collect();
    let name = |id: &str| names.get(id).copied().unwrap_or(id).to_string();
    let mut text = format!("{} {}\n", result.action, result.symbol);
    for node in &result.nodes {
        let _ = write!(
            text,
            "{} {} — {}:{}-{}",
            node.kind, node.name, node.file_path, node.start_line, node.end_line
        );
        if !node.signature.is_empty() {
            let _ = write!(text, " | {}", node.signature);
        }
        text.push('\n');
    }
    for edge in &result.edges {
        let _ = writeln!(
            text,
            "{} -{}-> {}",
            name(&edge.source_id),
            edge.kind,
            name(&edge.target_id)
        );
    }
    for path in &result.paths {
        let steps: Vec<String> = path.iter().map(|id| name(id)).collect();
        let _ = writeln!(text, "path: {}", steps.join(" -> "));
    }
    if result.truncated {
        text.push_str("(truncated)\n");
    }
    text
}

#[cfg(test)]
#[path = "../tests/unit/code_graph_tests.rs"]
mod tests;
