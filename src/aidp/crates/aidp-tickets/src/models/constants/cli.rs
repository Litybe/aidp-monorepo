/// JSON key marking a ticket whose detail was purged, added to the ticket object.
pub const DETAIL_PURGED_FIELD: &str = "detailPurged";

/// Reserved service name under which unroutable tickets are parked.
pub const UNROUTED_SERVICE: &str = "unrouted";

/// Reason recorded when a cancellation is given none.
pub const DEFAULT_CANCEL_REASON: &str = "cancelled-by-user";

/// Help text of `aidp ticket new`.
pub const HELP_NEW: &str = "Create a new local ticket. Body precedence: `--body-file` > `--body` > `--stdin` > the default template. Prints `{\"key\": ...}`";

/// Help text of `aidp ticket import`.
pub const HELP_IMPORT: &str = "Compare the legacy `TODO/` notes with the database. With `--retry`, inserts the notes whose key the database lacks; a note whose key exists never updates it and is listed as a conflict unless it is the note recorded at import";

/// Help text of `aidp ticket render`.
pub const HELP_RENDER: &str = "Print a ticket's body exactly as it will be passed as the `prompt` input (lot 9a) — no frontmatter, no added heading";

/// Help text of `aidp ticket edit`.
pub const HELP_EDIT: &str = "Edit a ticket's frontmatter (never the body). `--service` delegates to the same code path as `route`";

/// Help text of `aidp ticket status`.
pub const HELP_STATUS: &str = "Manual status transition, actor=human, journalled. Refused explicitly (non-zero exit) if illegal";

/// Help text of `aidp ticket route`.
pub const HELP_ROUTE: &str = "Move a ticket to another service (and, optionally, set its template), or — with `--from-unrouted` — re-route the whole `unrouted/` backlog in one non-interactive batch. Exactly one of \"a KEY and --service\" or `--from-unrouted` is required; see [`route_mode`] for the exact validation";

/// Help text of `aidp ticket archive`.
pub const HELP_ARCHIVE: &str =
    "Archive the done/cancelled tickets older than `local.archive_after_days`";

/// Help text of `aidp ticket start`.
pub const HELP_START: &str = "Start a dispatcher-driven pipeline run for one ticket right now, bypassing the scheduler. Declared here only so `clap` renders its help and parses its arguments — this crate stays HTTP-free by decision (no `ureq`, no `aidp-gateway` dependency), so `aidp-cli`'s `main.rs` (which already depends on both crates) intercepts `aidp ticket start` and calls the gateway client itself before [`crate::run`] is ever invoked. Reaching the `Start` arm in `run_inner` means that interception in `main.rs` was removed";

/// Help text of `aidp ticket plan`.
pub const HELP_PLAN: &str = "What the dispatcher would launch right now, computed LOCALLY with no running daemon: opens the store directly, lists `todo` + `queued` tickets, builds a [`plan::TemplateCatalog`] from the injected skill root (an empty catalog, with a stderr warning, when it is absent or unreadable), and calls [`plan::plan`] with an EMPTY `running` slice and [`plan::Verdict::unconstrained`] — a CLI invocation outside the daemon cannot see the daemon's running sessions or its budget verdict, so this answers \"what would launch if nothing else were running and the budget were unconstrained\", not \"what will the daemon do on its next tick\". For the daemon-aware answer, including real occupancy and the real budget, use `aidp gateway dispatcher status` instead. Prints the resulting [`plan::DispatchPlan`]";

/// Help text of `aidp ticket dispatch`.
pub const HELP_DISPATCH: &str = "Ask the running daemon to run one dispatch tick now, instead of waiting for its next scheduled tick. Declared here only so `clap` renders its help and parses its arguments — like [`Op::Start`], this is served by `aidp-cli`'s `main.rs` (via the gateway client) and never reaches [`crate::run`]. Reaching the `Dispatch` arm in `run_inner` means that interception in `main.rs` was removed. For the local, no-daemon preview of what a tick would launch, use [`Op::Plan`] instead";

/// Help text of `aidp ticket budget`.
pub const HELP_BUDGET: &str = "Explain the token-budget verdict the daemon computed on its last tick: windows (utilization and reset instant), thresholds, reserve (learned or configured), sessions not yet reflected in the snapshot, and the resulting verdict. Declared here only so `clap` renders its help and parses its arguments — like [`Op::Start`] and [`Op::Dispatch`], this verb is served by `aidp-cli`'s `main.rs` through the gateway client and never reaches [`crate::run`], because this crate is deliberately HTTP-free";

/// Help text of the `--reason` filter of `aidp ticket list`.
pub const HELP_LIST_REASON: &str = "Keep only tickets whose `autopilot.blocked_reason` equals this value, e.g. `needs-routing`. Applied after the store's own filters, in this file — `ListFilter` itself gains no field for it";

/// Help text of the `--from-unrouted` flag of `aidp ticket route`.
pub const HELP_ROUTE_FROM_UNROUTED: &str = "Non-interactive batch: re-route every ticket parked under `service: unrouted` against the current routing rules, moving and unblocking every one that now matches. Mutually exclusive with KEY/`--service`";
