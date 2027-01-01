//! The `aidp findings` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum FindingsOp {
    /// Merge N axis findings.json files into one: severity_counts recomputed,
    /// checks merged by id (worst wins), findings deduped; a bad axis is degraded.
    Merge {
        /// One findings.json per axis; the label defaults to the file stem.
        /// Repeat per input; prefer --label since every axis is named `findings.json`.
        #[arg(long = "input")]
        inputs: Vec<PathBuf>,
        /// `axis=path` — an explicitly-labelled input, in addition to --input.
        #[arg(long = "label")]
        labels: Vec<String>,
        /// Where to write the merged findings.json.
        #[arg(long)]
        out: PathBuf,
    },
}
