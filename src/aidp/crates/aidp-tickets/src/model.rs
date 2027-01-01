//! The ticket domain model: `Ticket` and its enums, the status transition
//! matrix, and the derived-field recomputation. Pure data + pure functions —
//! no I/O. Parsing/rendering the note format lives in `note.rs`; ordering
//! lives in `order.rs`; journalling a transition lives in `ledger.rs`.

use crate::models::constants::cli::{
    ISSUE_BUG, ISSUE_SPIKE, ISSUE_STORY, ISSUE_TASK, SOURCE_EXPECTED, STATUS_CANCELED,
    STATUS_EXPECTED, STATUS_IN_PROGRESS_FLAT, STATUS_IN_PROGRESS_SNAKE, STATUS_IN_REVIEW_FLAT,
    STATUS_IN_REVIEW_SNAKE,
};
use crate::models::enums::adoption_reason::AdoptionReason;
use crate::models::enums::pr_state::PrState;
use crate::models::track::Track;
use chrono::{DateTime, Utc};
use serde::de::{self, Visitor};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

aidp_util::string_enum! {
    /// A ticket's lifecycle state (vision §6).
    ///
    /// `failed` is deliberately **not** a variant here, even though the state
    /// diagram in vision §6 draws a `failed` node. It is not a status a ticket
    /// ever sits in — it is one of the `autopilot.blocked_reason` values
    /// (`needs-routing`, `failed`, `gate:<stage>`, `no-pr`, `pr-closed`,
    /// `cancelled-by-user`). The lot's decision: a retry is modelled as the
    /// ordinary transition `in-progress -> todo`, with the caller setting
    /// `reason: "failed"` on the journalled event and incrementing
    /// `autopilot.attempts` — see `retry_is_in_progress_to_todo` below.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Status {
        Todo = "todo",
        Queued = "queued",
        InProgress = "in-progress",
        InReview = "in-review",
        Done = "done",
        Blocked = "blocked",
        Cancelled = "cancelled",
    }
}

impl Status {
    /// The explicit adjacency matrix from vision §6. Not a heuristic: every
    /// legal edge is listed, and anything not listed (including every
    /// self-edge) is illegal.
    fn allowed_targets(from: Status) -> &'static [Status] {
        use Status::*;
        match from {
            Todo => &[Queued, InProgress, Blocked, Cancelled],
            Queued => &[InProgress, Todo, Blocked, Cancelled],
            InProgress => &[InReview, Done, Blocked, Todo, Cancelled],
            InReview => &[Done, Blocked, Cancelled],
            Blocked => &[Todo, Queued, InProgress, InReview, Cancelled],
            Done => &[Todo, Cancelled],
            Cancelled => &[Todo],
        }
    }

    /// `done` or `cancelled`: the work on the ticket is over.
    pub fn is_finished(self) -> bool {
        matches!(self, Status::Done | Status::Cancelled)
    }

    /// Is `from -> to` a legal edge of the matrix?
    ///
    /// `actor` is accepted for signature stability (a future lot may make the
    /// matrix actor-dependent) but is not consulted here: the matrix itself
    /// is the same for every actor in this lot. The one actor-specific rule
    /// — a human needs `--force` to leave `in-progress` — lives in [`guard`],
    /// which is the function callers should actually use to decide.
    pub fn can_transition(from: Status, to: Status, actor: Actor) -> bool {
        let _ = actor;
        from != to && Self::allowed_targets(from).contains(&to)
    }
}

impl FromStr for Status {
    type Err = anyhow::Error;

    /// Case-insensitive; `in_progress`, `inprogress` and `canceled` are accepted too. The command
    /// line and the HTTP API both read a status here.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lowered = s.trim().to_ascii_lowercase();
        if let Some(status) = Status::from_label(&lowered) {
            return Ok(status);
        }
        match lowered.as_str() {
            STATUS_IN_PROGRESS_SNAKE | STATUS_IN_PROGRESS_FLAT => Ok(Status::InProgress),
            STATUS_IN_REVIEW_SNAKE | STATUS_IN_REVIEW_FLAT => Ok(Status::InReview),
            STATUS_CANCELED => Ok(Status::Cancelled),
            _ => anyhow::bail!("unknown status `{s}`: expected {STATUS_EXPECTED}"),
        }
    }
}

aidp_util::string_enum! {
    /// Who is asking for a transition. Recorded on every journalled event.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Actor {
        Cli = "cli",
        Dispatcher = "dispatcher",
        Sync = "sync",
        Human = "human",
        Flow = "flow",
    }
}

/// Decide whether `from -> to` may proceed for `actor`, composing the
/// transition matrix with the one actor rule of vision §6: a human-initiated
/// transition that leaves `in-progress` is refused unless `force` is `true`.
/// This is what `aidp ticket status` calls, and the returned error is what it
/// prints verbatim on refusal.
///
/// In this lot `force` only forces this one transition and lets the caller
/// journal it; it does not touch any session, because there is no dispatcher
/// or daemon yet to cancel one. A later lot that adds `--force` killing a
/// running session does that around this call, not inside it.
pub fn guard(from: Status, to: Status, actor: Actor, force: bool) -> anyhow::Result<()> {
    guard_with_reason(from, to, actor, force, None)
}

/// [`guard`] that also accepts the adoption shortcuts out of `todo`/`queued`,
/// recognised by `reason` and `actor`.
pub fn guard_with_reason(
    from: Status,
    to: Status,
    actor: Actor,
    force: bool,
    reason: Option<AdoptionReason>,
) -> anyhow::Result<()> {
    if is_adoption(from, to, actor, reason) {
        return Ok(());
    }
    if !Status::can_transition(from, to, actor) {
        let allowed = Status::allowed_targets(from)
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(aidp_core::DomainError::Conflict(
            crate::models::constants::messages::illegal_transition(
                &from.to_string(),
                &to.to_string(),
                &allowed,
            ),
        )
        .into());
    }
    if actor == Actor::Human && from == Status::InProgress && !force {
        return Err(aidp_core::DomainError::Conflict(
            crate::models::constants::messages::force_required(
                &from.to_string(),
                &to.to_string(),
                &actor.to_string(),
            ),
        )
        .into());
    }
    Ok(())
}

/// True for the adoption edges: an already delivered ticket skips the run.
fn is_adoption(from: Status, to: Status, actor: Actor, reason: Option<AdoptionReason>) -> bool {
    if !matches!(from, Status::Todo | Status::Queued) {
        return false;
    }
    matches!(
        (to, actor, reason),
        (
            Status::InReview,
            Actor::Dispatcher,
            Some(AdoptionReason::Adopted)
        ) | (
            Status::Done,
            Actor::Dispatcher,
            Some(AdoptionReason::AdoptedMerged)
        ) | (Status::InReview, Actor::Human, Some(AdoptionReason::Adopt))
    )
}

aidp_util::string_enum! {
    /// Ticket priority, most to least urgent (`prio:*` labels map onto it).
    ///
    /// `Deserialize` is hand-written below (delegating to [`FromStr`]) rather
    /// than derived: the derived impl would only accept the exact `PascalCase`
    /// wire form, so a hand-edited `priority: high` in Obsidian would fail
    /// `serde_yaml::from_value::<Ticket>` and drop the *whole ticket* from every
    /// listing (see `note::parse` / `store::collect_notes`). `Serialize` stays
    /// derived: rendered notes still write the canonical `High` etc.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub enum Priority {
        Highest = "Highest",
        High = "High",
        Medium = "Medium",
        Low = "Low",
        Lowest = "Lowest",
    }
}

impl Priority {
    /// 1 (`Highest`) .. 5 (`Lowest`).
    pub fn rank(self) -> u8 {
        match self {
            Priority::Highest => 1,
            Priority::High => 2,
            Priority::Medium => 3,
            Priority::Low => 4,
            Priority::Lowest => 5,
        }
    }
}

impl FromStr for Priority {
    type Err = anyhow::Error;

    /// Case-insensitive name (`high`), `P1`..`P5`, or bare `1`..`5`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "highest" | "p1" | "1" => Ok(Priority::Highest),
            "high" | "p2" | "2" => Ok(Priority::High),
            "medium" | "p3" | "3" => Ok(Priority::Medium),
            "low" | "p4" | "4" => Ok(Priority::Low),
            "lowest" | "p5" | "5" => Ok(Priority::Lowest),
            _ => anyhow::bail!(
                "unknown priority `{s}`: expected highest/high/medium/low/lowest, P1..P5, or 1..5"
            ),
        }
    }
}

impl<'de> Deserialize<'de> for Priority {
    /// Delegates to [`FromStr`] — case-insensitive, and tolerant of
    /// `P1`..`P5`/`1`..`5` too — for both a quoted string and an unquoted
    /// YAML integer. See the type's doc comment for why this is hand-written
    /// instead of derived.
    ///
    /// `deserialize_any` (rather than `deserialize_str`) is what makes the
    /// unquoted form work: a hand-edited `priority: 1` reaches `note::parse`
    /// as a `serde_yaml::Value::Number`, not a string, and serde_yaml does
    /// not coerce a number into a string on its own. Without this, that
    /// integer would fail deserialization, and since serde has no partial
    /// success, the *whole* ticket — not just this field — would drop out of
    /// `note::parse` and disappear from every listing.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct PriorityVisitor;

        impl<'de> Visitor<'de> for PriorityVisitor {
            type Value = Priority;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(
                    "a priority name such as `high`, `P1`..`P5`, or a bare 1..5, quoted or not",
                )
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Priority::from_str(v).map_err(de::Error::custom)
            }

            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                self.visit_str(&v.to_string())
            }

            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                self.visit_str(&v.to_string())
            }
        }

        deserializer.deserialize_any(PriorityVisitor)
    }
}

aidp_util::string_enum! {
    /// Where a ticket's frontmatter came from — a mirror of a GitHub issue, or
    /// authored locally by `aidp ticket new`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Source {
        Github = "github",
        Local = "local",
    }
}

impl Source {
    /// GitHub ranks ahead of Local in the dequeue order: 0, 1.
    pub fn rank(self) -> u8 {
        match self {
            Source::Github => 0,
            Source::Local => 1,
        }
    }
}

impl FromStr for Source {
    type Err = anyhow::Error;

    /// Case-insensitive `github` or `local`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Source::from_label(&s.trim().to_ascii_lowercase())
            .ok_or_else(|| anyhow::anyhow!("unknown source `{s}`: expected {SOURCE_EXPECTED}"))
    }
}

/// Ticket type (a `bug` label makes a GitHub mirror a `Bug`).
///
/// `Deserialize` is hand-written below, for the same reason as [`Priority`]:
/// the derived impl only accepts exact `PascalCase`, and a hand-edited
/// `type: bug` in Obsidian must not sink the whole ticket. `Serialize` stays
/// derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub enum IssueType {
    Story,
    Task,
    Bug,
    Spike,
}

impl IssueType {
    /// The lowercase name, as routing rules match it.
    pub fn as_str(self) -> &'static str {
        match self {
            IssueType::Story => ISSUE_STORY,
            IssueType::Task => ISSUE_TASK,
            IssueType::Bug => ISSUE_BUG,
            IssueType::Spike => ISSUE_SPIKE,
        }
    }
}

impl FromStr for IssueType {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            ISSUE_STORY => Ok(IssueType::Story),
            ISSUE_TASK => Ok(IssueType::Task),
            ISSUE_BUG => Ok(IssueType::Bug),
            ISSUE_SPIKE => Ok(IssueType::Spike),
            _ => anyhow::bail!("unknown issue type `{s}`: expected story/task/bug/spike"),
        }
    }
}

impl<'de> Deserialize<'de> for IssueType {
    /// Deserialize a string and delegate to [`FromStr`] — case-insensitive.
    /// See the type's doc comment for why this is hand-written instead of
    /// derived.
    ///
    /// Unlike [`Priority`], this stays a plain `String::deserialize` and does
    /// not accept an unquoted YAML integer. That's deliberate, not an
    /// oversight: `IssueType::from_str` advertises no numeric shorthand — it
    /// only ever accepts `story`/`task`/`bug`/`spike` — so there is no bare
    /// number this impl needs to tolerate. The day `IssueType` grows a
    /// numeric form of its own, this impl has to move to the same
    /// `deserialize_any` + `Visitor` shape `Priority` uses above.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::from_str(&s).map_err(serde::de::Error::custom)
    }
}

/// A pull request associated with an autopilot attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pr {
    pub url: String,
    #[serde(default)]
    pub number: Option<u64>,
    #[serde(default)]
    pub state: Option<PrState>,
    /// Set by the caller once the PR link comment was posted on the issue.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub commented: bool,
}

aidp_util::string_enum! {
    /// Lane of a ticket: `dev` (worktree flows, in parallel), `to-test` (dev done, waits for the Unity
    /// test lane) or `testing` (the test flow runs in the main checkout of the project).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum Phase {
        #[default]
        Dev = "dev",
        ToTest = "to-test",
        Testing = "testing",
    }
}

impl Phase {
    /// The phase named `text`, ignoring case.
    pub fn parse(text: &str) -> Option<Phase> {
        Self::ALL
            .into_iter()
            .find(|phase| phase.as_str().eq_ignore_ascii_case(text.trim()))
    }
}

/// The dispatcher/autopilot bookkeeping carried on every ticket, whether or
/// not any autopilot lot has run yet.
///
/// `#[serde(default)]` sits on the struct AND on every field, deliberately
/// redundant: it is the same forward/backward compatibility rule as
/// `SessionRecord` in `aidp-gateway::sessions` — a note written before a
/// field existed still parses (the field defaults), and a note written by a
/// newer `aidp` with a field this build does not know about round-trips
/// through `serde_yaml::Mapping` at the `note.rs` layer rather than being
/// rejected here.
///
/// Every field but `attempts` renders explicitly as `null` when absent
/// (no `skip_serializing_if`) so a freshly created ticket's frontmatter shows
/// the whole shape up front, matching the vision §5.1 example.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Autopilot {
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub queued_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub run_id: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub pr: Option<Pr>,
    #[serde(default)]
    pub blocked_reason: Option<String>,
    /// Set by a manual `aidp ticket start` (lot 9a) to jump the dequeue
    /// order. Carried here so the field survives a round-trip through this
    /// lot, but `order.rs` in this lot does not read it yet — a ticket with
    /// `manual_priority: true` sorts exactly like one without it until the
    /// dispatcher lot implements the jump.
    #[serde(default)]
    pub manual_priority: Option<bool>,
    /// True once a human filed the ticket under a service: the GitHub sync then treats it as routed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub routed_by_hand: bool,
    /// True when the ticket was found already delivered and moved to
    /// review or done without a run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adopted: bool,
    /// Merge commit of the PR, set when the release watch is armed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_sha: Option<String>,
    /// Release tag of the merged PR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_tag: Option<String>,
    /// Deadline after which the release watch gives up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_watch_until: Option<DateTime<Utc>>,
    /// Delivery flow that drives this ticket instead of a pipeline session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    /// Lane of the ticket (`dev` when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    /// When the ticket entered its current phase: orders the test lane (oldest first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_at: Option<DateTime<Utc>>,
    /// Local parent and blockers: the dispatcher holds the ticket back while a blocker is open.
    #[serde(
        default,
        skip_serializing_if = "crate::models::ticket_links::TicketLinks::is_empty"
    )]
    pub links: crate::models::ticket_links::TicketLinks,
}

impl Autopilot {
    /// The phase, `dev` when none is recorded.
    pub fn phase(&self) -> Phase {
        self.phase.unwrap_or_default()
    }

    /// Records `phase` and the time it began.
    pub fn set_phase(&mut self, phase: Phase, now: DateTime<Utc>) {
        if self.phase() != phase || self.phase_at.is_none() {
            self.phase_at = Some(now);
        }
        self.phase = Some(phase);
    }
}

/// The frontmatter of a ticket note (vision §5.1). The note's own `aidp:
/// ticket` marker is not a field here — `note.rs` owns that marker and the
/// Markdown body around this struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    pub key: String,
    pub source: Source,
    #[serde(rename = "type")]
    pub r#type: IssueType,
    pub summary: String,
    pub status: Status,
    pub priority: Priority,
    /// Derived by [`Ticket::recompute_derived`]; defaults to `0` so a note
    /// written before this field existed still parses (it is fixed on the
    /// next save).
    #[serde(default)]
    pub priority_rank: u8,
    pub service: String,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub track: Option<Track>,
    /// Route that matched in `routing.yaml` (the `repos:` entry), absent when none did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// Delivery flow the dispatcher starts for this ticket, resolved from its route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub epic: Option<String>,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milestone: Option<crate::models::milestone::Milestone>,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    /// Present only for `source: github` — a local ticket has no `github:`
    /// key at all in its rendered frontmatter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<crate::models::github_meta::GithubMeta>,
    #[serde(default)]
    pub autopilot: Autopilot,
    /// Derived by [`Ticket::recompute_derived`].
    #[serde(default)]
    pub tags: Vec<String>,
}

impl Ticket {
    /// A `todo` task of medium priority created at `now`, every optional field empty.
    pub fn new(
        key: impl Into<String>,
        source: Source,
        summary: impl Into<String>,
        service: impl Into<String>,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            key: key.into(),
            source,
            r#type: IssueType::Task,
            summary: summary.into(),
            status: Status::Todo,
            priority: Priority::Medium,
            priority_rank: 0,
            service: service.into(),
            template: None,
            track: None,
            route: None,
            flow: None,
            labels: Vec::new(),
            components: Vec::new(),
            epic: None,
            assignee: None,
            milestone: None,
            created: now,
            updated: now,
            github: None,
            autopilot: Autopilot::default(),
            tags: Vec::new(),
        }
    }

    /// Recompute `priority_rank` and `tags` from the ticket's current
    /// `priority`, `status`, `service` and `source`.
    ///
    /// Called by the store on every save — never by the note renderer, which
    /// only ever writes what is already on the struct. Consequence: editing
    /// `priority:` by hand in Obsidian leaves `priority_rank` (and the
    /// `aidp/ticket/<status>` tag, if `status:` was also hand-edited) stale
    /// until the next `aidp ticket` command touches the note. That is
    /// accepted behaviour for this lot, not a bug to fix with a file
    /// watcher: `aidp` is the only writer of derived fields, by design.
    pub fn recompute_derived(&mut self) {
        self.priority_rank = self.priority.rank();
        self.tags = vec![
            "aidp/ticket".to_string(),
            format!("aidp/ticket/{}", self.status.as_str()),
            format!("service/{}", self.service),
            format!("source/{}", self.source.as_str()),
        ];
        if self.is_bug() {
            self.tags
                .push(crate::models::constants::lane::BUG_TAG.to_string());
        }
    }

    /// A bug ticket: runs in the bug lane and is tested before any other.
    pub fn is_bug(&self) -> bool {
        self.r#type == IssueType::Bug
    }
}

#[cfg(test)]
#[path = "../tests/unit/model_core_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/model_tests.rs"]
mod model_tests;

#[cfg(test)]
#[path = "../tests/unit/spelling_tests.rs"]
mod spelling_tests;
