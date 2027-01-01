//! The `aidp ticket` subcommand tree.

use crate::args::common::DaemonUrl;
use crate::models::ticket_args::{ISSUE_TYPE, PRIORITY, SOURCE, STATUS, TRACK};
use aidp_tickets::model::{IssueType, Priority, Source, Status};
use aidp_tickets::models::track::Track;
use clap::Subcommand;
use std::path::PathBuf;

/// The `aidp ticket` verbs.
#[derive(Subcommand, Debug)]
pub enum Op {
    /// Create a new local ticket; body precedence `--body-file` > `--body` > `--stdin` > template.
    /// Prints `{"key": ...}`.
    #[command(
        about = "Create a new local ticket. Body precedence: `--body-file` > `--body` > `--stdin` > the default template. Prints `{\"key\": ...}`"
    )]
    New {
        #[arg(long)]
        service: String,
        #[arg(long)]
        summary: String,
        /// Ticket type (default: task).
        #[arg(long = "type", value_parser = ISSUE_TYPE)]
        issue_type: Option<IssueType>,
        /// Priority name, P1..P5, or 1..5 (default: medium).
        #[arg(long, value_parser = PRIORITY)]
        priority: Option<Priority>,
        #[arg(long = "body-file")]
        body_file: Option<PathBuf>,
        #[arg(long)]
        body: Option<String>,
        /// Read the body from stdin.
        #[arg(long)]
        stdin: bool,
        /// Comma-separated, e.g. `a,b`.
        #[arg(long)]
        labels: Option<String>,
        #[arg(long)]
        template: Option<String>,
        /// Pipeline depth.
        #[arg(long, value_parser = TRACK)]
        track: Option<Track>,
        #[arg(long)]
        epic: Option<String>,
        /// Bypass `store::check_service`'s "known service" check.
        #[arg(long = "allow-unknown-service")]
        allow_unknown_service: bool,
    },
    /// List tickets in dequeue order.
    List {
        /// Comma-separated status names, e.g. `todo,blocked`.
        #[arg(long, value_parser = STATUS, value_delimiter = ',')]
        status: Vec<Status>,
        #[arg(long)]
        service: Option<String>,
        /// Ticket origin.
        #[arg(long, value_parser = SOURCE)]
        source: Option<Source>,
        #[arg(long)]
        archived: bool,
        /// Keep only tickets whose `autopilot.blocked_reason` equals this value.
        #[arg(
            long,
            help = "Keep only tickets whose `autopilot.blocked_reason` equals this value, e.g. `needs-routing`. Applied after the store's own filters, in this file — `ListFilter` itself gains no field for it"
        )]
        reason: Option<String>,
    },
    /// Show one ticket: frontmatter + body (json = `Ticket` + body).
    Show {
        #[arg(value_name = "KEY")]
        key: String,
    },
    /// Print a ticket's body exactly as passed as the `prompt` input.
    /// No frontmatter, no added heading.
    #[command(
        about = "Print a ticket's body exactly as it will be passed as the `prompt` input (lot 9a) — no frontmatter, no added heading"
    )]
    Render {
        #[arg(value_name = "KEY")]
        key: String,
    },
    /// Edit a ticket's fields and, with `--body`, `--body-file` or `--stdin`, its text.
    /// `--service` delegates to `route`.
    #[command(
        about = "Edit a ticket's frontmatter (never the body). `--service` delegates to the same code path as `route`"
    )]
    Edit {
        #[arg(value_name = "KEY")]
        key: String,
        #[arg(long, value_parser = PRIORITY)]
        priority: Option<Priority>,
        #[arg(long)]
        service: Option<String>,
        #[arg(long)]
        template: Option<String>,
        #[arg(long, value_parser = TRACK)]
        track: Option<Track>,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long)]
        labels: Option<String>,
        #[arg(long)]
        epic: Option<String>,
        /// Replace the ticket text with the content of this file.
        #[arg(long = "body-file")]
        body_file: Option<PathBuf>,
        /// Replace the ticket text with this text.
        #[arg(long)]
        body: Option<String>,
        /// Replace the ticket text with the standard input.
        #[arg(long)]
        stdin: bool,
    },
    /// Manual status transition, actor=human, journalled.
    /// Refused with a non-zero exit if illegal.
    #[command(
        about = "Manual status transition, actor=human, journalled. Refused explicitly (non-zero exit) if illegal"
    )]
    Status {
        #[arg(value_name = "KEY")]
        key: String,
        #[arg(value_name = "STATUS", value_parser = STATUS)]
        status: Status,
        #[arg(long)]
        reason: Option<String>,
        /// Required to leave `in-progress` as a human-initiated transition.
        #[arg(long)]
        force: bool,
    },
    /// Move a ticket to another service, or re-route the `unrouted/` backlog with `--from-unrouted`.
    /// Exactly one of "KEY and --service" or `--from-unrouted` is required.
    #[command(
        about = "Move a ticket to another service (and, optionally, set its template), or — with `--from-unrouted` — re-route the whole `unrouted/` backlog in one non-interactive batch. Exactly one of \"a KEY and --service\" or `--from-unrouted` is required; see [`route_mode`] for the exact validation"
    )]
    Route {
        #[arg(
            value_name = "KEY",
            conflicts_with = "from_unrouted",
            requires = "service"
        )]
        key: Option<String>,
        #[arg(long, conflicts_with = "from_unrouted")]
        service: Option<String>,
        #[arg(long)]
        template: Option<String>,
        /// Re-route every ticket parked under `unrouted` against the current rules.
        /// Mutually exclusive with KEY/`--service`.
        #[arg(
            long = "from-unrouted",
            help = "Non-interactive batch: re-route every ticket parked under `service: unrouted` against the current routing rules, moving and unblocking every one that now matches. Mutually exclusive with KEY/`--service`",
            required_unless_present = "key"
        )]
        from_unrouted: bool,
    },
    /// `status <KEY> cancelled`, actor=human, default reason `cancelled-by-user`.
    Cancel {
        #[arg(value_name = "KEY")]
        key: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Read the transition journal, most recent last.
    Log {
        #[arg(value_name = "KEY")]
        key: Option<String>,
        /// Keeps the N most recent events (newest by instant, then by insertion), listed oldest first.
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Compare the legacy `TODO/` notes with the database; `--retry` inserts the notes whose key is missing.
    #[command(
        about = "Compare the legacy `TODO/` notes with the database. With `--retry`, inserts the notes whose key the database lacks; a note whose key exists never updates it and is listed as a conflict unless it is the note recorded at import"
    )]
    Import {
        /// Insert the notes whose key is absent from the database, instead of only listing them.
        #[arg(long)]
        retry: bool,
    },
    /// Archive the done and cancelled tickets older than `local.archive_after_days`.
    #[command(about = "Archive the done/cancelled tickets older than `local.archive_after_days`")]
    Archive,
    /// Start a pipeline run for one ticket now, bypassing the scheduler.
    /// Declared here for help and parsing only; `aidp-cli` serves it through the gateway client.
    #[command(
        about = "Start a dispatcher-driven pipeline run for one ticket right now, bypassing the scheduler. Declared here only so `clap` renders its help and parses its arguments — this crate stays HTTP-free by decision (no `ureq`, no `aidp-gateway` dependency), so `aidp-cli`'s `main.rs` (which already depends on both crates) intercepts `aidp ticket start` and calls the gateway client itself before [`crate::run`] is ever invoked. Reaching the `Start` arm in `run_inner` means that interception in `main.rs` was removed"
    )]
    Start {
        #[arg(value_name = "KEY")]
        key: String,
        /// Start even if the ticket's project already looks busy.
        #[arg(long)]
        force: bool,
        #[arg(long)]
        service: Option<String>,
        #[arg(long)]
        template: Option<String>,
        /// Pipeline depth.
        #[arg(long, value_parser = TRACK)]
        track: Option<Track>,
        #[command(flatten)]
        url: DaemonUrl,
    },
    /// Adopt an existing PR for a ticket (actor human).
    /// Declared here for help and parsing only; `aidp-cli` serves it through the gateway client.
    Adopt {
        #[arg(value_name = "KEY")]
        key: String,
        /// The PR to adopt: a number or a URL.
        #[arg(long)]
        pr: String,
        #[command(flatten)]
        url: DaemonUrl,
    },
    /// Mirror the open issues of the configured GitHub repositories as tickets
    /// (`GH-<n>` of the repository's service), then write each mirror's state label back.
    /// Prints the sync report.
    Sync {
        /// Ticket source to pull; only `github` exists.
        #[arg(long, default_value = "github", value_parser = ["github"])]
        source: String,
        /// Only this repository (`owner/name`).
        #[arg(long)]
        repo: Option<String>,
        /// Open issues read per repository (default: `github.limit`).
        #[arg(long)]
        limit: Option<u32>,
        /// Compute the report, write nothing (no ticket, no label).
        #[arg(long)]
        dry_run: bool,
    },
    /// Replace the single `aidp:*` state label of a GitHub mirror's issue.
    /// `STATE` is a suffix such as `review` or a full label such as `aidp:review`.
    Label {
        #[arg(value_name = "KEY")]
        key: String,
        #[arg(value_name = "STATE")]
        state: String,
    },
    /// Close the issue of a GitHub mirror (a bug merged into its parent branch is not closed by GitHub itself).
    Close {
        #[arg(value_name = "KEY")]
        key: String,
    },
    /// Post a comment on the issue of a GitHub mirror.
    Comment {
        #[arg(value_name = "KEY")]
        key: String,
        /// File holding the comment; `-` reads standard input.
        #[arg(long = "body-file", conflicts_with = "body")]
        body_file: Option<String>,
        /// The comment text.
        #[arg(long)]
        body: Option<String>,
        /// Append the ticket's token cost line to the comment.
        #[arg(long = "cost-footer")]
        cost_footer: bool,
    },
    /// Local preview of [`plan::plan`] with no daemon, nothing running and an unconstrained budget.
    /// For the daemon-aware answer use `aidp gateway dispatcher status`.
    #[command(
        about = "What the dispatcher would launch right now, computed LOCALLY with no running daemon: opens the store directly, lists `todo` + `queued` tickets, builds a [`plan::TemplateCatalog`] from the injected skill root (an empty catalog, with a stderr warning, when it is absent or unreadable), and calls [`plan::plan`] with an EMPTY `running` slice and [`plan::Verdict::unconstrained`] — a CLI invocation outside the daemon cannot see the daemon's running sessions or its budget verdict, so this answers \"what would launch if nothing else were running and the budget were unconstrained\", not \"what will the daemon do on its next tick\". For the daemon-aware answer, including real occupancy and the real budget, use `aidp gateway dispatcher status` instead. Prints the resulting [`plan::DispatchPlan`]"
    )]
    Plan,
    /// Ask the running daemon to run one dispatch tick now.
    /// Declared for help and parsing only; `aidp-cli` serves it. For a local preview use [`Op::Plan`].
    #[command(
        about = "Ask the running daemon to run one dispatch tick now, instead of waiting for its next scheduled tick. Declared here only so `clap` renders its help and parses its arguments — like [`Op::Start`], this is served by `aidp-cli`'s `main.rs` (via the gateway client) and never reaches [`crate::run`]. Reaching the `Dispatch` arm in `run_inner` means that interception in `main.rs` was removed. For the local, no-daemon preview of what a tick would launch, use [`Op::Plan`] instead"
    )]
    Dispatch {
        /// Compute the tick's plan without actually launching anything.
        #[arg(long)]
        dry_run: bool,
        #[command(flatten)]
        url: DaemonUrl,
    },
    /// Explain the token-budget verdict the daemon computed on its last tick.
    /// Declared for help and parsing only; `aidp-cli` serves it through the gateway client.
    #[command(
        about = "Explain the token-budget verdict the daemon computed on its last tick: windows (utilization and reset instant), thresholds, reserve (learned or configured), sessions not yet reflected in the snapshot, and the resulting verdict. Declared here only so `clap` renders its help and parses its arguments — like [`Op::Start`] and [`Op::Dispatch`], this verb is served by `aidp-cli`'s `main.rs` through the gateway client and never reaches [`crate::run`], because this crate is deliberately HTTP-free"
    )]
    Budget {
        #[command(flatten)]
        url: DaemonUrl,
    },
}

/// How the ticket vault is located, filled from the global `--vault` and
/// `--workspace-root` flags before a ticket command runs.
#[derive(Clone)]
pub struct TicketLoc {
    /// The global `--vault` value.
    pub vault: Option<PathBuf>,
    /// The global `--workspace-root` value.
    pub workspace_root: Option<PathBuf>,
}
