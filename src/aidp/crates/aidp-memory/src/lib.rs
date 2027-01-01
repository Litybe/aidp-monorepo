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

pub use code_graph::{format_skeleton, import_graphify, import_scip};
pub use embedder::{Embedder, Model2VecEmbedder};
pub use error::{MemoryError, Result};
pub use hybrid::HybridRetriever;
pub use indexer::Indexer;
pub use knowledge_inbox::KnowledgeInbox;
pub use knowledge_ingest::KnowledgeIngestor;
pub use manager::MemoryManager;
pub use model_resolver::{
    load_default_embedder, model_dir, model_status, model_weights_bytes, resolve_model,
};
pub use models::add_outcome::AddOutcome;
pub use models::code_edge::CodeEdge;
pub use models::code_node::CodeNode;
pub use models::context_block::ContextBlock;
pub use models::context_request::ContextRequest;
pub use models::enums::{
    Domain, GraphAction, GraphEdgeKind, MemoryKind, MemoryStatus, NoteStatus, RefType, Route,
    Source,
};
pub use models::graph_import_report::GraphImportReport;
pub use models::graph_query::GraphQuery;
pub use models::graph_result::GraphResult;
pub use models::hit::Hit;
pub use models::index_options::IndexOptions;
pub use models::index_report::IndexReport;
pub use models::index_root::IndexRoot;
pub use models::memory::Memory;
pub use models::model_status::ModelStatus;
pub use models::new_memory::NewMemory;
pub use models::packed::Packed;
pub use models::project_ref::ProjectRef;
pub use models::search_query::SearchQuery;
pub use models::shared_embedder::SharedEmbedder;
pub use pack::{pack, render_markdown};
pub use project::{is_registered, resolve_project};
pub use remote_embedder::{quiet_remote_embedder, remote_embedder, RemoteEmbedder};
pub use retriever::{Bm25Retriever, Retriever};
pub use retriever_factory::{build_retriever, install_vault_glossary};
pub use stage_context::KnowledgeContextProvider;
pub use store::{db_path, MemoryStore};

#[cfg(test)]
#[path = "../tests/unit/support.rs"]
mod test_support;

#[cfg(test)]
#[path = "../tests/unit/enum_labels_tests.rs"]
mod enum_labels_tests;
