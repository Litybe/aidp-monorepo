//! Ticket texts as chunks of the `ticket` source, fed from the ticket database instead of files.

use crate::chunking::markdown::chunk_markdown;
use crate::embedder::Embedder;
use crate::embedding_index::embed_pending;
use crate::error::Result;
use crate::files::upsert_file;
use crate::indexer::{delete_chunks, insert_chunks};
use crate::models::constants::markdown::TITLE_PREFIX;
use crate::models::constants::paths::MARKDOWN_EXT;
use crate::models::constants::tickets::{TICKET_PATH_PREFIX, TICKET_TITLE_SEPARATOR};
use crate::models::enums::source::Source;
use crate::models::project_ref::ProjectRef;
use crate::models::stored_file::StoredFile;
use crate::models::ticket_index_report::TicketIndexReport;
use crate::models::ticket_text::TicketText;
use crate::store::MemoryStore;
use crate::text::short_hash;
use rusqlite::{params, OptionalExtension};
use std::path::PathBuf;

const HASH_OF_PATH: &str =
    "SELECT hash FROM files WHERE project = ?1 AND source = ?2 AND path = ?3";
const DELETE_LEGACY_CHUNKS: &str =
    "DELETE FROM chunks WHERE project = ?1 AND source = ?2 AND path NOT LIKE ?3";
const DELETE_LEGACY_FILES: &str =
    "DELETE FROM files WHERE project = ?1 AND source = ?2 AND path NOT LIKE ?3";

/// Path under which the chunks of ticket `key` are stored.
pub fn ticket_path(key: &str) -> String {
    format!("{TICKET_PATH_PREFIX}{key}.{MARKDOWN_EXT}")
}

fn document_of(ticket: &TicketText) -> String {
    let mut text = format!(
        "{TITLE_PREFIX}{}{TICKET_TITLE_SEPARATOR}{}\n\n{}",
        ticket.key, ticket.summary, ticket.body
    );
    let limit = usize::try_from(aidp_core::settings::current().memory.max_file_bytes())
        .unwrap_or(usize::MAX);
    if text.len() > limit {
        let mut end = limit;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// Indexes the text of `tickets` under `project`: a ticket whose text hash is unchanged is left
/// alone, the others are chunked again. The chunks of the old file-based ticket index go too. Chunks
/// lacking a vector are embedded with `embedder`.
pub fn index_ticket_texts(
    store: &MemoryStore,
    embedder: &dyn Embedder,
    project: &str,
    tickets: &[TicketText],
) -> Result<TicketIndexReport> {
    let reference = ProjectRef {
        key: project.to_string(),
        root: PathBuf::new(),
    };
    let source = Source::Ticket.as_str();
    let current_paths = format!("{TICKET_PATH_PREFIX}%");
    let mut report = store.write(|transaction| {
        let legacy_removed = transaction.execute(
            DELETE_LEGACY_CHUNKS,
            params![project, source, current_paths],
        )?;
        let mut report = TicketIndexReport {
            legacy_removed,
            ..TicketIndexReport::default()
        };
        transaction.execute(DELETE_LEGACY_FILES, params![project, source, current_paths])?;
        for ticket in tickets {
            let text = document_of(ticket);
            let hash = short_hash(&text);
            let path = ticket_path(&ticket.key);
            let previous: Option<String> = transaction
                .query_row(HASH_OF_PATH, params![project, source, path], |row| {
                    row.get(0)
                })
                .optional()?;
            if previous.as_deref() == Some(hash.as_str()) {
                report.unchanged += 1;
                continue;
            }
            delete_chunks(transaction, project, Source::Ticket, &path)?;
            let chunks = chunk_markdown(&text, &ticket.key);
            insert_chunks(
                transaction,
                &reference,
                Source::Ticket,
                &path,
                0,
                &chunks,
                None,
            )?;
            let file = StoredFile {
                hash,
                mtime: 0,
                size: text.len() as i64,
            };
            upsert_file(transaction, project, source, &path, &file)?;
            if previous.is_some() {
                report.updated += 1;
            } else {
                report.indexed += 1;
            }
        }
        Ok(report)
    })?;
    report.embedded = embed_pending(store, embedder, project, Some(Source::Ticket))?;
    Ok(report)
}

#[cfg(test)]
#[path = "../tests/unit/ticket_text_tests.rs"]
mod tests;
