//! The `aidp cost` subcommand tree.

use crate::args::common::{DaemonUrl, StateDirArgs};
use crate::args::parsers::parse_baseline;
use aidp_core::cost::repricing::ALL_BASELINES_SELECTOR;
use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum CostOp {
    /// Cost of one run by stage and model plus the total, always paired with
    /// its provenance (`jsonl` | `budget` | `unavailable`), never a silent 0.
    Show {
        /// Id of the run to price.
        #[arg(long)]
        run: String,
    },
    /// Append one numeric JSONL line per sub-agent to the durable routing ledger
    /// (default `<vault>/Knowledge/<repo>/_routing/decisions.jsonl`); write failures are swallowed.
    Ledger {
        /// Id of the run to record.
        #[arg(long)]
        run: String,
        /// Ledger file to append to instead of the default.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Replay this run's observed token volumes at an alternate tier's prices.
    /// Cost only: says nothing about the alternate model's quality.
    Counterfactual {
        /// Id of the run to replay.
        #[arg(long)]
        run: String,
        /// Tier to price the run at, or `all`.
        #[arg(long, default_value = ALL_BASELINES_SELECTOR, value_parser = parse_baseline)]
        baseline: String,
    },
    /// Token cost of one ticket from the daemon (flows, steps, stages, models, window share);
    /// `--format footer` prints the one-line report footer instead.
    Ticket {
        /// Ticket key (the `origin.ref` of its flow sessions).
        key: String,
        #[command(flatten)]
        url: DaemonUrl,
    },
    /// Recompute the stored cost of every session through the provider that ran it. Prints
    /// old -> new per provider and changes nothing unless `--apply`. Back up the database first.
    RecostSessions {
        /// Write the new costs; without it the command only reports.
        #[arg(long)]
        apply: bool,
        #[command(flatten)]
        state: StateDirArgs,
    },
    /// Flag cost outliers via the Iglewicz-Hoaglin modified z-score (median + MAD).
    /// Exits 6 (negative verdict) if an outlier is found.
    Anomaly {
        /// Repository whose runs are compared.
        #[arg(long)]
        repo: String,
        /// Only compare runs of this pipeline template.
        #[arg(long)]
        template: Option<String>,
        /// Only compare the last N runs.
        #[arg(long)]
        last: Option<usize>,
    },
}
