//! The dispatcher's decision: given the eligible candidates, what is already
//! running, the budget guard's verdict and the template catalog, decide what
//! to launch next. [`plan`] is the ONLY place this decision is made — both
//! the daemon's tick and `aidp ticket plan` call it, so the two can never
//! disagree.
//!
//! Pure by construction: no filesystem writes, no network, no process
//! spawning, no clock reads beyond what the caller hands in via `running`.
//! The one non-pure corner is [`TemplateCatalog::from_skill_root`], a
//! separate constructor the caller uses to build one of `plan`'s inputs
//! ahead of time — `plan` itself never touches disk.
//!
//! This module must not depend on `aidp-gateway`: the dependency goes the
//! other way. `TemplateCatalog` is a minimal,
//! hand-rolled read of `templates/*.yaml`, not a reuse of whatever richer
//! template model the other crates have.

use aidp_core::models::constants::run_inputs::INPUT_PROMPT;
use aidp_util::paths::same_path;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::blockers;
use crate::model::{Source, Status, Ticket};
use crate::models::constants::cli::UNROUTED_SERVICE;
use crate::models::enums::origin_kind::OriginKind;
use crate::models::enums::{DispatcherLaunch, LaunchDetail};
use crate::models::track::Track;

/// Template input carrying a GitHub issue number (issue mode of `dev-unity` and its siblings).
pub const ISSUE_INPUT: &str = "issue";

/// Wire prefix of [`PlanSkipReason::WaitingOn`].
pub const SKIP_WAITING_ON_PREFIX: &str = "waiting-on:";

/// Separator between blocker keys in the wire form of [`PlanSkipReason::WaitingOn`].
pub const WAITING_ON_SEPARATOR: &str = ",";

/// A dispatch session already running, as tracked by the daemon (its
/// session table, not this crate's store). `origin_kind` distinguishes a
/// session the dispatcher itself launched (`"dispatcher"`) from one a human
/// started interactively (e.g. `"ui"`): per vision D4, a UI session still
/// occupies its project (so the dispatcher will not double-launch it) but
/// does NOT consume a dispatcher slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningSlot {
    pub project: String,
    pub origin_kind: String,
    pub ticket_key: Option<String>,
    pub started_at_ms: i64,
    /// The session works in the project's main checkout (not in a worktree). Only such a
    /// session occupies the project; a pipeline run in a worktree does not.
    #[serde(default = "default_main_checkout")]
    pub main_checkout: bool,
    /// The session works in the project's test checkout (the Unity test lane's clone). Only such
    /// a session blocks a test launch; it never blocks a dev or bug flow.
    #[serde(default)]
    pub test_checkout: bool,
}

fn default_main_checkout() -> bool {
    true
}

/// Whether `cwd` is the project's main checkout `project_path`: case, `/` vs `\` and a
/// `\\?\` prefix are ignored, as is a trailing separator.
pub fn is_main_checkout(cwd: &str, project_path: &str) -> bool {
    !project_path.trim().is_empty() && same_path(cwd.trim(), project_path.trim())
}

/// The demand a launch carries into its pipeline run, mirroring the
/// dual-mode `issue` / `prompt` inputs of `dev-unity` and its siblings.
///
/// `plan` has no access to the ticket store, so a `Prompt` demand's
/// `prompt` field is filled in here with an EMPTY STRING as a placeholder —
/// it is the caller's job (the daemon, via `TicketStore::get`) to substitute
/// the ticket's rendered body for it before writing the pipeline's inputs
/// file. This is the one place in this contract a reader is likely to be
/// surprised by, so it is spelled out here rather than only at the call
/// site.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Demand {
    /// The GitHub issue the run reads itself (`issue` input).
    Issue {
        number: u64,
    },
    Prompt {
        prompt: String,
        feature: String,
    },
}

/// One ticket the plan decided to launch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Launch {
    pub key: String,
    pub service: String,
    pub template: String,
    pub track: Track,
    pub demand: Demand,
    pub manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<LaunchDetail>,
    /// Delivery flow the dispatcher starts instead of a session, from the ticket's route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// True for a launch of the test lane (the `test_flow`, in the project's main checkout).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
}

/// Why a candidate was NOT launched this tick.
///
/// [`PlanSkipReason::as_str`] returns the wire strings — a contract shared with
/// the daemon's state file, its HTTP API and the docs. Do not change them
/// without updating all three.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanSkipReason {
    ProjectBusy,
    NoSlot,
    NeedsRouting,
    NoTemplate,
    TemplateWithoutDemandMode,
    Budget(String),
    Paused,
    WorktreeCap(Vec<String>),
    BranchCheckedOutElsewhere,
    WaitingOn(Vec<String>),
    /// The test lane of the project is full (`dispatcher.test_slots`).
    NoTestSlot,
    /// A flow run still owns the ticket: it takes no slot from the next candidates.
    FlowOwned,
    /// `dispatcher.launch` is `flow` and the ticket names no flow.
    NoFlow,
}

/// Wire slug of [`PlanSkipReason::NoFlow`].
pub const SKIP_NO_FLOW: &str = "no-flow";

/// Detail of [`PlanSkipReason::NoFlow`].
pub const NO_FLOW_DETAIL: &str =
    "no flow named: set `flow` for the service in routing.yaml, or start a flow by name";

/// Wire slug of [`PlanSkipReason::WorktreeCap`].
pub const SKIP_WORKTREE_CAP: &str = "worktree-cap";

/// Wire slug of [`PlanSkipReason::BranchCheckedOutElsewhere`].
pub const SKIP_BRANCH_CHECKED_OUT_ELSEWHERE: &str = "branch-checked-out-elsewhere";

/// Outcome of the per-project worktree cap for one ticket.
#[derive(Debug, Clone, PartialEq)]
pub enum CapVerdict {
    Allow,
    Cap(Vec<String>),
}

/// Decide whether a project at `alive` worktrees may open one more.
/// A ticket that already owns its worktree (`has_own`) is always allowed.
pub fn cap_verdict(alive: &[String], max: usize, has_own: bool) -> CapVerdict {
    if has_own || alive.len() < max {
        CapVerdict::Allow
    } else {
        CapVerdict::Cap(alive.to_vec())
    }
}

/// The worktree holders of one lane: the bug tickets of `holders` (those in `bug_keys`) when
/// `bug`, the others otherwise.
pub fn lane_holders(holders: &[String], bug_keys: &HashSet<String>, bug: bool) -> Vec<String> {
    holders
        .iter()
        .filter(|key| bug_keys.contains(*key) == bug)
        .cloned()
        .collect()
}

impl PlanSkipReason {
    /// The wire form, e.g. `project-busy` or `budget:<detail>`.
    pub fn as_str(&self) -> String {
        match self {
            PlanSkipReason::ProjectBusy => "project-busy".to_string(),
            PlanSkipReason::NoSlot => "no-slot".to_string(),
            PlanSkipReason::NoTestSlot => "no-test-slot".to_string(),
            PlanSkipReason::FlowOwned => "owned-by-flow".to_string(),
            PlanSkipReason::NoFlow => SKIP_NO_FLOW.to_string(),
            PlanSkipReason::NeedsRouting => "needs-routing".to_string(),
            PlanSkipReason::NoTemplate => "no-template".to_string(),
            PlanSkipReason::TemplateWithoutDemandMode => "template-without-demand-mode".to_string(),
            PlanSkipReason::Budget(detail) => format!("budget:{detail}"),
            PlanSkipReason::Paused => "paused".to_string(),
            PlanSkipReason::WorktreeCap(_) => SKIP_WORKTREE_CAP.to_string(),
            PlanSkipReason::BranchCheckedOutElsewhere => {
                SKIP_BRANCH_CHECKED_OUT_ELSEWHERE.to_string()
            }
            PlanSkipReason::WaitingOn(keys) => {
                format!(
                    "{SKIP_WAITING_ON_PREFIX}{}",
                    keys.join(WAITING_ON_SEPARATOR)
                )
            }
        }
    }

    /// Human text kept apart from the stable slug, when the reason has any.
    pub fn detail(&self) -> Option<String> {
        match self {
            PlanSkipReason::WorktreeCap(holders) => Some(holders.join(", ")),
            PlanSkipReason::NoFlow => Some(NO_FLOW_DETAIL.to_string()),
            _ => None,
        }
    }
}

/// The full result of one dispatch decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchPlan {
    pub launches: Vec<Launch>,
    pub skipped: Vec<(String, PlanSkipReason)>,
    pub slots_used: usize,
    pub slots_max: usize,
    /// Test flows running (all projects) and the per-project ceiling.
    #[serde(default)]
    pub test_slots_used: usize,
    #[serde(default)]
    pub test_slots_max: usize,
    /// Bug lane: bug tickets running (sessions and flows) and the ceiling.
    #[serde(default)]
    pub bug_slots_used: usize,
    #[serde(default)]
    pub bug_slots_max: usize,
}

/// What the flow engine runs right now, per lane, for [`plan_with_lanes`].
#[derive(Debug, Clone, Default)]
pub struct LaneLoad<'a> {
    /// Routing table: gives the `test_flow` of a ticket in the test lane.
    pub routing: Option<&'a crate::config::Routing>,
    /// Dev flows running (worktrees): they use `dispatcher.slots` like dispatcher sessions.
    pub dev_flows: usize,
    /// Test flows holding or waiting for the main checkout, per project.
    pub test_flows: HashMap<String, usize>,
    /// Bug flows running (worktrees): they use `dispatcher.bug_slots`, never a dev slot.
    pub bug_flows: usize,
    /// Keys of the bug tickets: a dispatcher session on one of them uses a bug slot.
    pub bug_keys: HashSet<String>,
    /// Status of the tickets named by local links: a local blocker blocks until it is done.
    pub statuses: HashMap<String, Status>,
}

/// The token-budget guard's verdict for this tick, as [`plan_with_lanes`] consumes it: how many
/// launches are left and, when there is a limit to explain, why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetGate {
    pub max_launches: usize,
    pub reason: Option<String>,
}

impl BudgetGate {
    /// No budget constraint at all: every free slot may be used.
    pub fn unconstrained() -> BudgetGate {
        BudgetGate {
            max_launches: usize::MAX,
            reason: None,
        }
    }

    /// The budget refuses every launch this tick, for `reason`.
    pub fn blocked(reason: impl Into<String>) -> BudgetGate {
        BudgetGate {
            max_launches: 0,
            reason: Some(reason.into()),
        }
    }

    pub fn max_launches(&self) -> usize {
        self.max_launches
    }
}

/// A minimal, read-only view over the pipeline templates: for each template
/// id, the set of top-level `inputs:` keys it declares.
#[derive(Debug, Clone, Default)]
pub struct TemplateCatalog {
    inputs_by_template: HashMap<String, Vec<String>>,
}

impl TemplateCatalog {
    /// Read every `*.yaml` directly under `<skill_root>/templates/` (NOT its
    /// `legacy/` subdirectory, nor any other subdirectory) as a raw
    /// [`serde_yaml::Value`], and record each template's `id` (falling back
    /// to the file stem when absent) with the KEYS of its top-level
    /// `inputs:` mapping.
    ///
    /// Tolerant by design: an unreadable file, a file that is not valid
    /// YAML, or a `templates/` directory that does not exist at all, is
    /// skipped (or yields an empty catalog) with a `tracing` warning —
    /// never an error. The daemon must keep ticking when someone leaves a
    /// broken template on disk.
    ///
    /// Only the PRESENCE of an `inputs:` key is recorded, never its value or
    /// default: `templates/dev-discovery.yaml` declares `prompt` with the
    /// literal sentinel default `false` (falsy, consumed by a `when:` guard
    /// at composition time), and treating that falsy default as "input
    /// absent" would silently break the already-shipped double-demand
    /// templates `dev-csharp`, `dev-lambda-tsgit` and `dev-discovery` itself.
    pub fn from_skill_root(skill_root: &Path) -> TemplateCatalog {
        let mut catalog = TemplateCatalog::empty();
        let dir = skill_root.join("templates");
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                tracing::warn!(
                    "cannot read templates dir {}: {e}; using an empty catalog",
                    dir.display()
                );
                return catalog;
            }
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    tracing::warn!(
                        "skipping unreadable directory entry under {}: {e}",
                        dir.display()
                    );
                    continue;
                }
            };
            let path = entry.path();
            // Skips `legacy/` (and any other subdirectory) by construction:
            // `read_dir` does not recurse, so a directory entry is simply
            // never treated as a template file.
            if !path.is_file() {
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
                continue;
            }

            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) => {
                    tracing::warn!("skipping unreadable template {}: {e}", path.display());
                    continue;
                }
            };
            let value: serde_yaml::Value = match serde_yaml::from_str(&text) {
                Ok(value) => value,
                Err(e) => {
                    tracing::warn!("skipping invalid template {}: {e}", path.display());
                    continue;
                }
            };

            let id = value
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                        .to_string()
                });
            let inputs = value
                .get("inputs")
                .and_then(|v| v.as_mapping())
                .map(|mapping| {
                    mapping
                        .keys()
                        .filter_map(|k| k.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            catalog.insert(&id, inputs);
        }

        catalog
    }

    /// An empty catalog: no template known.
    pub fn empty() -> TemplateCatalog {
        TemplateCatalog {
            inputs_by_template: HashMap::new(),
        }
    }

    /// Record `template_id` as declaring exactly `inputs` (by key). For
    /// tests, and for a CLI-side build that already has the parsed
    /// templates in hand.
    pub fn insert(&mut self, id: &str, inputs: Vec<String>) {
        self.inputs_by_template.insert(id.to_string(), inputs);
    }

    /// Does `template_id` declare a top-level input named `input`?
    pub fn declares(&self, template_id: &str, input: &str) -> bool {
        self.inputs_by_template
            .get(template_id)
            .is_some_and(|inputs| inputs.iter().any(|i| i == input))
    }

    /// Is `template_id` known to this catalog at all?
    pub fn known(&self, template_id: &str) -> bool {
        self.inputs_by_template.contains_key(template_id)
    }
}

/// Build the [`Launch`] a single ticket would produce, applying only the
/// routing/demand-mode checks — unrouted service, missing/unknown template,
/// a template that declares no demand mode usable by this ticket. NOT the
/// project-busy, slot-ceiling or budget checks: those are [`plan`]'s own
/// pre-filter over the whole candidate set, orthogonal to whether a launch
/// can be BUILT for this one ticket at all.
///
/// Factored out of `plan`'s own loop so it has exactly one home: the
/// dispatcher's forced-during-wait path (`aidp ticket start --force` while
/// `mode: waiting`, vision §7.3 / lot 10a's "Attente et reprise dans le
/// dispatcher") needs this same per-ticket logic for its one forced ticket,
/// deliberately WITHOUT the slot/budget gate it is bypassing — duplicating
/// ~30 lines of routing/demand logic here and in the dispatcher was the
/// alternative, and this crate's own review history already flags that
/// drift as a recurring problem.
pub fn build_launch(t: &Ticket, templates: &TemplateCatalog) -> Result<Launch, PlanSkipReason> {
    ensure_routed(t)?;

    let issue = issue_of(t);
    if let Some(flow) = t.flow.as_deref().filter(|flow| !flow.is_empty()) {
        // A routed flow chooses its pipelines itself: no template is needed.
        let template = t.template.clone().unwrap_or_default();
        return Ok(Launch {
            flow: Some(flow.to_string()),
            ..launch_for(t, template, demand_for(t, issue))
        });
    }

    let template = match t.template.as_deref() {
        Some(tpl) if !tpl.is_empty() => tpl,
        _ => return Err(PlanSkipReason::NoTemplate),
    };

    let issue_usable = issue.filter(|_| templates.declares(template, ISSUE_INPUT));
    let prompt_usable = templates.declares(template, INPUT_PROMPT);
    if !templates.known(template) || (issue_usable.is_none() && !prompt_usable) {
        return Err(PlanSkipReason::TemplateWithoutDemandMode);
    }

    // Without a usable issue mode, the check above guarantees a prompt mode.
    Ok(launch_for(
        t,
        template.to_string(),
        demand_for(t, issue_usable),
    ))
}

fn ensure_routed(t: &Ticket) -> Result<(), PlanSkipReason> {
    if t.service.is_empty() || t.service == UNROUTED_SERVICE {
        return Err(PlanSkipReason::NeedsRouting);
    }
    Ok(())
}

/// The issue number of a GitHub mirror.
fn issue_of(t: &Ticket) -> Option<u64> {
    t.github
        .as_ref()
        .filter(|_| t.source == Source::Github)
        .map(|github| github.number)
}

fn demand_for(t: &Ticket, issue: Option<u64>) -> Demand {
    match issue {
        Some(number) => Demand::Issue { number },
        None => Demand::Prompt {
            prompt: String::new(),
            feature: t.key.clone(),
        },
    }
}

/// A dev-lane launch without a flow; callers override what differs.
fn launch_for(t: &Ticket, template: String, demand: Demand) -> Launch {
    Launch {
        key: t.key.clone(),
        service: t.service.clone(),
        template,
        track: t.track.unwrap_or(Track::Standard),
        demand,
        manual: t.autopilot.manual_priority == Some(true),
        detail: None,
        flow: None,
        test: false,
    }
}

fn budget_skip(budget: &BudgetGate) -> PlanSkipReason {
    PlanSkipReason::Budget(budget.reason.clone().unwrap_or_default())
}

/// [`build_launch`] under `mode`: with `flow`, a routed ticket naming no flow is refused.
pub fn build_dispatch_launch(
    t: &Ticket,
    templates: &TemplateCatalog,
    mode: DispatcherLaunch,
) -> Result<Launch, PlanSkipReason> {
    let built = build_launch(t, templates);
    let unnamed = mode == DispatcherLaunch::Flow && t.flow.as_deref().is_none_or(str::is_empty);
    match built {
        Err(PlanSkipReason::NeedsRouting) => Err(PlanSkipReason::NeedsRouting),
        _ if unnamed => Err(PlanSkipReason::NoFlow),
        other => other,
    }
}

/// The launch of a `to-test` ticket: its route's `test_flow`, in the test lane.
pub fn build_test_launch(
    t: &Ticket,
    routing: Option<&crate::config::Routing>,
) -> Result<Launch, PlanSkipReason> {
    ensure_routed(t)?;
    // The note may already carry a test flow (written by an earlier test launch): use it as is.
    let flow = t
        .flow
        .as_deref()
        .zip(routing)
        .and_then(|(flow, routing)| {
            routing
                .repos
                .values()
                .find_map(|entry| entry.test_flow.as_deref().filter(|tf| *tf == flow))
                .or_else(|| routing.test_flow_for(flow, t.route.as_deref()))
        })
        .ok_or(PlanSkipReason::NoTemplate)?;
    let template = t.template.clone().unwrap_or_default();
    Ok(Launch {
        flow: Some(flow.to_string()),
        test: true,
        ..launch_for(t, template, demand_for(t, issue_of(t)))
    })
}

/// Decide what to launch next, applying the rules in order:
///
/// 1. `cfg.paused` -> only the claim of a new ticket stops: every dev or bug candidate
///    (`todo` / `queued`, not yet in the test phase) is skipped as [`PlanSkipReason::Paused`].
///    The test lane of a ticket already started (phase `to-test`) still launches;
///    `slots_used` is reported honestly.
/// 2. `slots_used` counts only `running` entries with
///    `origin_kind == "dispatcher"` (vision D4: a UI session occupies its
///    project but does not consume a slot). The free budget is
///    `cfg.slots - slots_used`, further capped by `budget.max_launches()`.
/// 3. Candidates are sorted with [`crate::order::sort_key`] (manual priority
///    first) and filtered to [`Status::Todo`] / [`Status::Queued`].
/// 4. Per candidate, in order: unrouted service -> [`PlanSkipReason::NeedsRouting`];
///    missing template -> [`PlanSkipReason::NoTemplate`]; a template unknown to
///    `templates`, or one that declares no demand mode usable BY THIS
///    TICKET (`issue` only helps a `Source::Github` ticket; `prompt`
///    helps any ticket) -> [`PlanSkipReason::TemplateWithoutDemandMode`]; the
///    ticket's service already occupied (by any `running` entry, or by a
///    `Launch` already added this pass) -> [`PlanSkipReason::ProjectBusy`]; no
///    free slot -> [`PlanSkipReason::NoSlot`], or [`PlanSkipReason::Budget`] when
///    `budget.max_launches() == 0`; otherwise a [`Launch`] is emitted and a
///    slot consumed.
/// 5. The [`Demand`] on an emitted launch is `Demand::Issue` when the
///    template declares `issue` AND the ticket is a GitHub mirror,
///    otherwise `Demand::Prompt` (see [`Demand`]'s own doc comment for the
///    empty-`prompt`-string contract). `track` is the ticket's own `track`
///    or `"standard"`.
///
/// A local (non-mirror) ticket routed to an issue-only template legitimately
/// produces `TemplateWithoutDemandMode` — that is expected, not a bug to
/// work around with a fallback. A ticket whose route names a `flow` needs
/// no template: the launch carries the flow and the dispatcher starts it.
pub fn plan(
    candidates: &[Ticket],
    running: &[RunningSlot],
    budget: &BudgetGate,
    templates: &TemplateCatalog,
    cfg: &crate::config::DispatcherConfig,
) -> DispatchPlan {
    plan_with_lanes(
        candidates,
        running,
        budget,
        templates,
        cfg,
        &HashMap::new(),
        &LaneLoad::default(),
    )
}

/// Open blockers of `ticket` (`waiting-on:<key>`), GitHub and local.
fn open_blockers_of(ticket: &Ticket, statuses: &HashMap<String, Status>) -> Vec<String> {
    blockers::open(&crate::links::blockers_of(ticket, statuses))
}

/// Open-blocker edges of every candidate, keyed by ticket.
fn blocker_graph(
    candidates: &[Ticket],
    statuses: &HashMap<String, Status>,
) -> BTreeMap<String, Vec<String>> {
    candidates
        .iter()
        .map(|t| (t.key.clone(), open_blockers_of(t, statuses)))
        .collect()
}

/// The rank of a `to-test` ticket in its lane: manual promotion, bugs, then the oldest entry.
pub fn test_lane_key(t: &Ticket) -> (u8, u8, DateTime<Utc>, String) {
    (
        u8::from(t.autopilot.manual_priority != Some(true)),
        u8::from(!t.is_bug()),
        t.autopilot.phase_at.unwrap_or(t.updated),
        t.key.clone(),
    )
}

/// The dev and bug slots in use: what the dispatcher started plus the flows of each lane.
pub fn lane_usage(running: &[RunningSlot], lanes: &LaneLoad<'_>) -> (usize, usize) {
    let dispatched = || {
        running
            .iter()
            .filter(|r| r.origin_kind == OriginKind::Dispatcher.as_str())
    };
    let bugs = dispatched()
        .filter(|r| {
            r.ticket_key
                .as_ref()
                .is_some_and(|key| lanes.bug_keys.contains(key))
        })
        .count();
    (
        dispatched().count() - bugs + lanes.dev_flows,
        bugs + lanes.bug_flows,
    )
}

/// What both lane passes read.
struct PlanInputs<'a> {
    running: &'a [RunningSlot],
    budget: &'a BudgetGate,
    templates: &'a TemplateCatalog,
    cfg: &'a crate::config::DispatcherConfig,
    lanes: &'a LaneLoad<'a>,
    graph: BTreeMap<String, Vec<String>>,
    cyclic: BTreeSet<String>,
}

/// What the lane passes decided so far and the launch budget they share.
struct LanePicks {
    budget_left: usize,
    launches: Vec<Launch>,
    skipped: Vec<(String, PlanSkipReason)>,
}

/// [`plan`] with the three lanes, the per-project worktree cap (`worktree_holders` maps a project
/// to the keys of its tickets owning a worktree; holders are never capped) and the open blockers,
/// which hold a ticket back unless it is manual or in a blocker cycle.
/// Dev lane: `Todo`/`Queued` tickets, bounded by
/// `cfg.slots` (dispatcher sessions plus `lanes.dev_flows`). Bug lane: the bug tickets of that
/// queue, launched first and bounded by `cfg.bug_slots` beside the dev lane. Test lane, bugs first: tickets in phase `to-test`
/// (any of `Todo`/`Queued`/`InProgress`), launched with their `test_flow`, at most
/// `cfg.test_slots` per project, oldest first, a manual promotion ahead. A test launch never
/// uses a dev slot; the budget ceiling covers both.
pub fn plan_with_lanes(
    candidates: &[Ticket],
    running: &[RunningSlot],
    budget: &BudgetGate,
    templates: &TemplateCatalog,
    cfg: &crate::config::DispatcherConfig,
    worktree_holders: &HashMap<String, Vec<String>>,
    lanes: &LaneLoad<'_>,
) -> DispatchPlan {
    let graph = blocker_graph(candidates, &lanes.statuses);
    let inputs = PlanInputs {
        running,
        budget,
        templates,
        cfg,
        lanes,
        cyclic: blockers::cyclic_keys(&graph),
        graph,
    };
    let (slots_used, bug_slots_used) = lane_usage(running, lanes);
    let test_slots_used: usize = lanes.test_flows.values().sum();

    // The test lane picks first: both lanes draw on one launch budget.
    let mut picks = LanePicks {
        budget_left: budget.max_launches(),
        launches: Vec::new(),
        skipped: Vec::new(),
    };
    lane_test(&inputs, candidates, &mut picks);
    lane_dev(
        &inputs,
        candidates,
        worktree_holders,
        (slots_used, bug_slots_used),
        &mut picks,
    );

    DispatchPlan {
        launches: picks.launches,
        skipped: picks.skipped,
        slots_used,
        slots_max: cfg.slots as usize,
        test_slots_used,
        test_slots_max: cfg.test_slots as usize,
        bug_slots_used,
        bug_slots_max: cfg.bug_slots as usize,
    }
}

/// The test lane: the `to-test` tickets, at most `cfg.test_slots` per project.
fn lane_test(inputs: &PlanInputs<'_>, candidates: &[Ticket], picks: &mut LanePicks) {
    let test_slots_max = inputs.cfg.test_slots as usize;
    // Projects held by a session that is not a flow's: a flow lane must not start there either.
    // Only the test lane is gated by it, and only by a session in the test checkout: dev and bug
    // flows work in their own worktrees, so a session in the main checkout never blocks them.
    let test_checkout_busy: HashSet<String> = inputs
        .running
        .iter()
        .filter(|r| r.test_checkout && r.origin_kind != OriginKind::Flow.as_str())
        .map(|r| r.project.clone())
        .collect();

    let mut test_candidates: Vec<&Ticket> = candidates
        .iter()
        .filter(|t| t.autopilot.phase() == crate::model::Phase::ToTest)
        .filter(|t| matches!(t.status, Status::Todo | Status::Queued | Status::InProgress))
        .collect();
    test_candidates.sort_by_key(|t| test_lane_key(t));
    let mut test_launched: HashMap<String, usize> = HashMap::new();
    for t in test_candidates {
        let launch = match build_test_launch(t, inputs.lanes.routing) {
            Ok(launch) => launch,
            Err(skip_reason) => {
                picks.skipped.push((t.key.clone(), skip_reason));
                continue;
            }
        };
        // A parent whose test raised a bug waits for that bug (open blocker) before its next test.
        let open_keys = inputs.graph.get(&t.key).cloned().unwrap_or_default();
        if !launch.manual && !open_keys.is_empty() && !inputs.cyclic.contains(&t.key) {
            picks
                .skipped
                .push((t.key.clone(), PlanSkipReason::WaitingOn(open_keys)));
            continue;
        }
        if test_checkout_busy.contains(&launch.service) {
            picks
                .skipped
                .push((t.key.clone(), PlanSkipReason::ProjectBusy));
            continue;
        }
        let in_lane = inputs
            .lanes
            .test_flows
            .get(&launch.service)
            .copied()
            .unwrap_or(0)
            + test_launched.get(&launch.service).copied().unwrap_or(0);
        if in_lane >= test_slots_max {
            picks
                .skipped
                .push((t.key.clone(), PlanSkipReason::NoTestSlot));
            continue;
        }
        if picks.budget_left == 0 {
            picks
                .skipped
                .push((t.key.clone(), budget_skip(inputs.budget)));
            continue;
        }
        picks.budget_left = picks.budget_left.saturating_sub(1);
        *test_launched.entry(launch.service.clone()).or_insert(0) += 1;
        picks.launches.push(launch);
    }
}

/// The dev and bug lanes: the `todo` and `queued` tickets, bugs first; `used` is their slots taken.
fn lane_dev(
    inputs: &PlanInputs<'_>,
    candidates: &[Ticket],
    worktree_holders: &HashMap<String, Vec<String>>,
    used: (usize, usize),
    picks: &mut LanePicks,
) {
    let (slots_used, bug_slots_used) = used;
    let mut free = (inputs.cfg.slots as usize).saturating_sub(slots_used);
    let mut bug_free = (inputs.cfg.bug_slots as usize).saturating_sub(bug_slots_used);

    let mut sorted: Vec<Ticket> = candidates.to_vec();
    crate::order::sort(&mut sorted);
    sorted.sort_by_key(|t| !t.is_bug());

    // Every launch of this pass opens its own worktree: it counts against the cap at once.
    let mut worktree_holders = worktree_holders.clone();
    let mut occupied: HashSet<String> = inputs
        .running
        .iter()
        .filter(|r| r.main_checkout)
        .map(|r| r.project.clone())
        .collect();

    for t in sorted.iter().filter(|t| {
        matches!(t.status, Status::Todo | Status::Queued)
            && t.autopilot.phase() != crate::model::Phase::ToTest
    }) {
        if inputs.cfg.paused {
            picks.skipped.push((t.key.clone(), PlanSkipReason::Paused));
            continue;
        }
        let mut launch = match build_dispatch_launch(t, inputs.templates, inputs.cfg.launch) {
            Ok(launch) => launch,
            Err(skip_reason) => {
                picks.skipped.push((t.key.clone(), skip_reason));
                continue;
            }
        };

        let open_keys = inputs.graph.get(&t.key).cloned().unwrap_or_default();
        if !launch.manual && !open_keys.is_empty() {
            if inputs.cyclic.contains(&t.key) {
                launch.detail = Some(LaunchDetail::BlockerCycle);
            } else {
                picks
                    .skipped
                    .push((t.key.clone(), PlanSkipReason::WaitingOn(open_keys)));
                continue;
            }
        }

        let flow_launch = launch.flow.is_some();
        // A flow works in its own worktree: it never waits on a session in the main checkout.
        let busy = !flow_launch && occupied.contains(&launch.service);
        if busy {
            picks
                .skipped
                .push((t.key.clone(), PlanSkipReason::ProjectBusy));
            continue;
        }

        // The cap is per lane: dev and bug worktrees are counted apart.
        let holders = lane_holders(
            worktree_holders
                .get(&launch.service)
                .map(Vec::as_slice)
                .unwrap_or_default(),
            &inputs.lanes.bug_keys,
            t.is_bug(),
        );
        let has_own = holders.iter().any(|key| key == &t.key);
        if let CapVerdict::Cap(keys) =
            cap_verdict(&holders, inputs.cfg.max_worktrees_per_project, has_own)
        {
            picks
                .skipped
                .push((t.key.clone(), PlanSkipReason::WorktreeCap(keys)));
            continue;
        }

        let lane_free = if t.is_bug() { bug_free } else { free };
        if lane_free == 0 || picks.budget_left == 0 {
            if picks.budget_left == 0 {
                picks
                    .skipped
                    .push((t.key.clone(), budget_skip(inputs.budget)));
            } else {
                picks.skipped.push((t.key.clone(), PlanSkipReason::NoSlot));
            }
            continue;
        }

        if !flow_launch {
            occupied.insert(launch.service.clone());
        }
        if t.is_bug() {
            bug_free -= 1;
        } else {
            free -= 1;
        }
        picks.budget_left -= 1;
        let opened = worktree_holders.entry(launch.service.clone()).or_default();
        if !has_own {
            opened.push(t.key.clone());
        }
        picks.launches.push(launch);
    }
}

#[cfg(test)]
#[path = "../tests/unit/plan_tests.rs"]
mod plan_tests;
