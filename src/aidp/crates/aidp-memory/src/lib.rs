//! `aidp-memory`: the RAG index and the project memory manager.
//!
//! One SQLite database (`<gateway>/memory/memory.db`, FTS5 with BM25) holds
//! the chunks of the project corpus and the memories. Public entry points:
//! [`MemoryStore`], [`Indexer`], [`Retriever`] ([`Bm25Retriever`]) and
//! [`MemoryManager`]. This crate parses no arguments; the caller passes the
//! gateway directory and the project. Only [`remote_embedder`](mod@remote_embedder) reads the
//! environment, through `aidp-daemon-client` and `aidp-util`.

#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

pub mod agent_knowledge;
pub mod agent_roles;
pub mod chunking;
pub mod code_graph;
pub mod context;
pub mod distill;
pub mod embedder;
pub mod embedding_index;
pub mod error;
pub mod eval;
mod files;
pub mod glossary;
pub mod graph;
pub mod hook_context;
pub mod hybrid;
pub mod indexer;
pub mod knowledge_filter;
pub mod knowledge_inbox;
pub mod knowledge_ingest;
pub mod knowledge_note;
pub mod knowledge_proposals;
mod lenient;
pub mod manager;
mod memory_vectors;
pub mod mmr;
pub mod model_resolver;
pub mod models;
pub mod note_paths;
pub mod note_text;
pub mod note_vault;
pub mod pack;
pub mod project;
mod proposal_shape;
pub mod proposals;
pub mod remote_embedder;
pub mod retriever;
pub mod retriever_factory;
pub mod roots;
pub mod scip;
pub mod session_journal;
pub mod stage_context;
pub mod store;
pub mod text;
pub mod ticket_text;
pub mod vault_notes;
pub mod vector_cache;
pub mod vectors;

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
