use super::*;
use crate::indexer::insert_chunks;
use crate::models::enums::chunk_kind::ChunkKind;
use crate::models::raw_chunk::RawChunk;
use crate::test_support::{indexed_store, PROJECT};
use rusqlite::params;

fn search(store: &MemoryStore, root: Option<PathBuf>, text: &str) -> Vec<Hit> {
    Bm25Retriever::new(store, root)
        .search(&SearchQuery::new(PROJECT, text))
        .unwrap()
}

#[test]
fn french_question_with_accents_finds_the_bible_section() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    let hits = search(
        &store,
        None,
        "Comment fonctionne le double saut de l'héroïne ?",
    );
    assert_eq!(hits[0].source, Source::Bible);
    assert_eq!(hits[0].title, "Capacités de l'héroïne > Double saut");
    assert!(hits[0]
        .citation()
        .starts_with(".claude/BIBLE/03_heroine/capacites.md:L"));
}

#[test]
fn prefix_and_plural_match() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    let hits = search(&store, None, "gardiens forets");
    assert_eq!(hits[0].path, "Docs/GameDesign/boss.md");
}

#[test]
fn camel_case_query_hits_split_identifiers() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    let hits = search(&store, None, "apply damage");
    assert_eq!(hits[0].title, "Health.ApplyDamage");
}

#[test]
fn source_and_path_filters_apply() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    let retriever = Bm25Retriever::new(&store, None);
    let mut query = SearchQuery::new(PROJECT, "saut jump");
    query.sources = vec![Source::Code];
    let hits = retriever.search(&query).unwrap();
    assert!(hits.iter().all(|h| h.source == Source::Code));
    query.sources = Vec::new();
    query.path_glob = Some("Docs/**".into());
    let hits = retriever.search(&query).unwrap();
    assert!(hits.iter().all(|h| h.path.starts_with("Docs/")));
}

#[test]
fn graph_expansion_adds_called_neighbours_with_damped_score() {
    let dir = tempfile::tempdir().unwrap();
    let (store, project) = indexed_store(dir.path());
    let without = search(&store, None, "jumpHeight Jump");
    assert!(without.iter().all(|h| h.via == Via::Bm25));
    let with = search(&store, Some(project.root), "Jump");
    let neighbour = with
        .iter()
        .find(|h| h.title == "Health.ApplyDamage")
        .expect("neighbour via calls edge");
    assert_eq!(neighbour.via, Via::Graph);
    let direct = with
        .iter()
        .find(|h| h.title == "PlayerMovement.Jump")
        .unwrap();
    assert!(neighbour.score < direct.score);
}

#[test]
fn unmatched_query_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    assert!(search(&store, None, "zzzzqqq").is_empty());
}

#[test]
fn invalid_glob_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (store, _) = indexed_store(dir.path());
    let mut query = SearchQuery::new(PROJECT, "saut");
    query.path_glob = Some("[".into());
    assert!(Bm25Retriever::new(&store, None).search(&query).is_err());
}

const OTHER_PROJECT: &str = "other";
const LEGACY_SQL: &str = "SELECT c.id, bm25(chunks_fts, 5.0, 1.0, 2.0, 1.5) AS rank \
    FROM chunks_fts JOIN chunks c ON c.rowid = chunks_fts.rowid \
    WHERE chunks_fts MATCH ?1 AND (c.project = ?2 OR (c.project = '_global' AND c.source = 'knowledge')) \
    ORDER BY rank LIMIT ?3";

#[test]
fn scoped_candidates_match_the_filter_after_match_query() {
    let store = MemoryStore::open_in_memory().unwrap();
    store
        .write(|transaction| {
            let rows = [
                (PROJECT, "doc", "mine"),
                (OTHER_PROJECT, "doc", "foreign"),
                ("_global", "knowledge", "shared"),
                ("_global", "doc", "hidden"),
            ];
            for (index, (project, source, label)) in rows.iter().enumerate() {
                for copy in 0..4 {
                    transaction.execute(
                        "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, hash, mtime) \
                         VALUES (?1, ?2, ?3, ?4, 1, 1, ?5, ?6, 'h', 0)",
                        params![
                            format!("{project}:{source}:{index}#{copy}"),
                            project,
                            source,
                            format!("{label}{copy}.md"),
                            format!("gravity {label}"),
                            format!("gravity jump {} {label}", "dash ".repeat(copy)),
                        ],
                    )?;
                }
            }
            Ok(())
        })
        .unwrap();
    let query = SearchQuery::new(PROJECT, "gravity jump dash");
    let expression = match_expression(&query.text).unwrap();
    let hits = Bm25Retriever::new(&store, None)
        .candidates(&query, &expression, 100)
        .unwrap();
    let legacy: Vec<(String, f64)> = store
        .read(|connection| {
            let mut statement = connection.prepare(LEGACY_SQL)?;
            let rows = statement.query_map(params![expression, PROJECT, 100], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
            })?;
            Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
        })
        .unwrap();
    assert_eq!(legacy.len(), 8);
    assert_eq!(hits.len(), legacy.len());
    for (hit, (id, rank)) in hits.iter().zip(&legacy) {
        assert_eq!(&hit.id, id);
        assert_eq!(hit.score, -rank * source_weight(hit));
    }
    assert!(hits
        .iter()
        .all(|hit| !hit.id.starts_with(OTHER_PROJECT) && !hit.id.contains("doc:3#")));
}

#[test]
fn a_changed_source_weight_changes_the_lookup() {
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.memory.source_weights.ticket = 3.0;
    aidp_core::settings::install(settings);
    let hit = Hit {
        id: "t".to_string(),
        source: Source::Ticket,
        path: String::new(),
        line_start: 1,
        line_end: 1,
        title: String::new(),
        score: 1.0,
        text: String::new(),
        via: Via::Bm25,
    };
    assert_eq!(source_weight(&hit), 3.0);
}

/// Reading the raw field would return the absurd weight unchanged.
#[test]
fn an_out_of_range_source_weight_is_bounded() {
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.memory.source_weights.ticket = f64::MAX;
    aidp_core::settings::install(settings);
    let hit = Hit {
        id: "t".to_string(),
        source: Source::Ticket,
        path: String::new(),
        line_start: 1,
        line_end: 1,
        title: String::new(),
        score: 1.0,
        text: String::new(),
        via: Via::Bm25,
    };
    assert_eq!(source_weight(&hit), 1000.0);
}

#[test]
fn equal_scores_are_ordered_by_id() {
    let dir = tempfile::tempdir().unwrap();
    let (store, project) = indexed_store(dir.path());
    let chunk = [RawChunk {
        title: "Tie".into(),
        text: "quetzalcoatl".into(),
        line_start: 1,
        line_end: 1,
        kind: ChunkKind::Section,
        symbol: None,
    }];
    store
        .write(|transaction| {
            for path in ["Docs/z.md", "Docs/a.md"] {
                insert_chunks(transaction, &project, Source::Doc, path, 0, &chunk, None)?;
            }
            Ok(())
        })
        .unwrap();
    let hits = search(&store, None, "quetzalcoatl");
    let paths: Vec<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(paths, ["Docs/a.md", "Docs/z.md"]);
}
