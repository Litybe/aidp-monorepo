//! Closed sets of this crate, one enum per file.

pub mod chunk_kind;
pub mod distill_trigger;
pub mod domain;
pub mod graph_action;
pub mod graph_edge_kind;
pub mod graph_source_kind;
pub mod memory_kind;
pub mod memory_status;
pub mod model_state;
pub mod note_status;
pub mod proposal_action;
pub mod proposal_outcome;
pub mod proposal_scope;
pub mod ref_type;
pub mod route;
pub mod source;
pub mod via;

pub use chunk_kind::ChunkKind;
pub use distill_trigger::DistillTrigger;
pub use domain::Domain;
pub use graph_action::GraphAction;
pub use graph_edge_kind::GraphEdgeKind;
pub use graph_source_kind::GraphSourceKind;
pub use memory_kind::MemoryKind;
pub use memory_status::MemoryStatus;
pub use model_state::ModelState;
pub use note_status::NoteStatus;
pub use proposal_action::ProposalAction;
pub use proposal_outcome::ProposalOutcome;
pub use proposal_scope::ProposalScope;
pub use ref_type::RefType;
pub use route::Route;
pub use source::Source;
pub use via::Via;
