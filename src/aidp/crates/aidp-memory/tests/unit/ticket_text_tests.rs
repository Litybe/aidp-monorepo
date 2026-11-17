use super::*;
use crate::models::search_query::SearchQuery;
use crate::retriever::{Bm25Retriever, Retriever};
use crate::test_support::{HashEmbedder, FAKE_MODEL, PROJECT};

const LEGACY_PATH: &str = "TODO/game/GH-1.md";
const INSERT_LEGACY_CHUNK: &str = "INSERT INTO chunks (id, project, source, path, line_start, line_end, title, text, idents, hash, mtime, meta) VALUES ('legacy', ?1, 'ticket', ?2, 1, 1, 'old', 'vieux texte de ticket', '', 'h', 0, '{}')";
const COUNT_CHUNKS: &str = "SELECT COUNT(*) FROM chunks WHERE project = ?1 AND source = 'ticket'";
const COUNT_VECTORS: &str = "SELECT COUNT(*) FROM chunk_vectors v JOIN chunks c ON c.rowid = v.chunk_id WHERE c.source = 'ticket' AND c.project = ?1";

fn ticket(key: &str, summary: &str, body: &str) -> TicketText {
    TicketText {
        key: key.to_string(),
        summary: summary.to_string(),
        body: body.to_string(),
    }
}

fn count(store: &MemoryStore, sql: &str) -> i64 {
    store
        .read(|connection| Ok(connection.query_row(sql, params![PROJECT], |row| row.get(0))?))
        .unwrap()
}

fn find(store: &MemoryStore, text: &str) -> Vec<String> {
    let mut query = SearchQuery::new(PROJECT, text);
    query.sources = vec![Source::Ticket];
    Bm25Retriever::new(store, None)
        .search(&query)
        .unwrap()
        .into_iter()
        .map(|hit| hit.path)
        .collect()
}

#[test]
fn ticket_text_is_found_by_search_and_gets_vectors() {
    let store = MemoryStore::open_in_memory().unwrap();
    let embedder = HashEmbedder::new(FAKE_MODEL);
    let report = index_ticket_texts(
        &store,
        &embedder,
        PROJECT,
        &[
            ticket("GH-7", "Dash esquive", "Le dash traverse les ennemis."),
            ticket("GH-8", "Menu", "Bouton rejouer"),
        ],
    )
    .unwrap();
    assert_eq!(
        (report.indexed, report.updated, report.unchanged),
        (2, 0, 0)
    );
    assert!(report.embedded >= 2);
    assert_eq!(find(&store, "dash ennemis"), [ticket_path("GH-7")]);
    assert_eq!(count(&store, COUNT_VECTORS), count(&store, COUNT_CHUNKS));
}

#[test]
fn an_unchanged_text_is_skipped_and_a_changed_one_replaces_its_chunks() {
    let store = MemoryStore::open_in_memory().unwrap();
    let embedder = HashEmbedder::new(FAKE_MODEL);
    let first = [ticket("GH-7", "Dash", "Le dash traverse les ennemis.")];
    index_ticket_texts(&store, &embedder, PROJECT, &first).unwrap();
    let again = index_ticket_texts(&store, &embedder, PROJECT, &first).unwrap();
    assert_eq!((again.indexed, again.updated, again.unchanged), (0, 0, 1));

    let edited = [ticket("GH-7", "Dash", "Le dash est supprime.")];
    let report = index_ticket_texts(&store, &embedder, PROJECT, &edited).unwrap();
    assert_eq!((report.updated, report.unchanged), (1, 0));
    assert!(find(&store, "traverse").is_empty());
    assert_eq!(find(&store, "supprime"), [ticket_path("GH-7")]);
}

#[test]
fn the_chunks_of_the_old_file_index_are_dropped() {
    let store = MemoryStore::open_in_memory().unwrap();
    store
        .write(|transaction| {
            transaction.execute(INSERT_LEGACY_CHUNK, params![PROJECT, LEGACY_PATH])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(find(&store, "vieux"), [LEGACY_PATH]);
    let embedder = HashEmbedder::new(FAKE_MODEL);
    let report = index_ticket_texts(&store, &embedder, PROJECT, &[]).unwrap();
    assert_eq!(report.legacy_removed, 1);
    assert!(find(&store, "vieux").is_empty());
}
