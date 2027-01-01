//! The `aidp pipeline` subcommand tree.

use clap::Subcommand;

#[derive(Subcommand)]
pub enum PipelineOp {
    /// List discovered pipelines.
    List,
    /// Print one pipeline, resolved from an id or a path.
    Show {
        /// Pipeline id or path.
        id_or_path: String,
    },
    /// Print the flattened effective pipeline (composites inlined, namespaced).
    Expand {
        /// Pipeline id or path to expand.
        #[arg(long)]
        pipeline: String,
    },
}
