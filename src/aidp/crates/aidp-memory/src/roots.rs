//! Vault folders the CLI and the daemon both index or read: knowledge roots and the mirrored ticket.

use crate::context::safe_issue;
use crate::models::constants::knowledge::KNOWLEDGE_DIR;
use crate::models::constants::schema::GLOBAL_PROJECT;
use crate::models::enums::Source;
use crate::models::index_root::IndexRoot;
use aidp_tickets::store::TicketStore;
use std::path::Path;

/// `<vault>/Knowledge/<project>`, indexed as `knowledge` under the same prefix.
pub fn knowledge_root(vault_root: &Path, project: &str) -> IndexRoot {
    IndexRoot {
        source: Source::Knowledge,
        dir: vault_root.join(KNOWLEDGE_DIR).join(project),
        prefix: format!("{KNOWLEDGE_DIR}/{project}"),
    }
}

/// `<vault>/Knowledge/_global`, the knowledge of the `_global` project.
pub fn global_knowledge_root(vault_root: &Path) -> IndexRoot {
    knowledge_root(vault_root, GLOBAL_PROJECT)
}

/// The note of `issue` mirrored in the vault for the repository at `project_root`.
pub fn ticket_mirror(vault_root: &Path, project_root: &Path, issue: &str) -> Option<String> {
    ticket_note(&TicketStore::open(vault_root).ok()?, project_root, issue)
}

/// Like [`ticket_mirror`], from a store the caller already opened.
pub fn ticket_note(store: &TicketStore, project_root: &Path, issue: &str) -> Option<String> {
    let issue = safe_issue(issue)?;
    let repo = aidp_core::vault::repo_segment(project_root);
    store.note_text(issue, &repo)
}

#[cfg(test)]
#[path = "../tests/unit/roots_tests.rs"]
mod tests;
