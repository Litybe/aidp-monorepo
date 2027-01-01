//! Per-feature project knowledge (v7).
//!
//! The knowledge base has **two layers**, and the split is the whole point:
//!
//! ```text
//! <vault>/Knowledge/<repo>/                  TRANSVERSE layer — one note per axis
//!   overview.md architecture.md events.md data.md domain.md operations.md
//! <vault>/Knowledge/<repo>/Features/         FEATURE layer — one note per business feature
//!   _Features.md                             generated index
//!   auto-exclusion-temporaire.md
//!   limites-de-depot.md
//! ```
//!
//! The transverse layer answers "what is this service"; it is read cold and
//! stays small. The feature layer answers "how does *this business capability*
//! actually work here" — the rules, the flow, the files, the edge cases — which
//! is the granularity an agent implementing a ticket needs and the one a single
//! `domain.md` cannot hold without turning into an unreadable 3000-line dump.
//!
//! The hard problem is not writing feature notes, it is deciding **which** note
//! a run must touch: a new business feature needs a new note, a change to an
//! existing one must land in the note that already exists (or the base silently
//! forks into `auto-exclusion.md`, `autoexclusion.md`, `auto-exclusion-v2.md`).
//! Left to prose instructions an agent gets that wrong often enough to matter,
//! so the decision is made **here**, deterministically, and exposed as
//! `aidp knowledge resolve` — the agent is told the answer, it does not guess it.

use crate::models::constants::knowledge_labels::{NOTE_STATUS_DEPRECATED, OVERSIZED_LABEL};
use crate::models::constants::scope::SCOPE_JSON_FILE;
use crate::models::constants::vault::{FEATURES_DIR, NOTE_PREFIX};
use crate::models::note_ranking::NoteRanking;
use crate::models::resolution_verdict::ResolutionVerdict;
use crate::models::vault::Vault;
use crate::text::yaml_str;
use aidp_util::text::{split_frontmatter, upsert_frontmatter};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Knowledge directory used when no vault is resolved.
pub const LEGACY_KNOWLEDGE_DIR: &str = ".aidp/knowledge";

/// The knowledge base of `workspace`: under `vault` when there is one, else inside the workspace.
pub fn dir_for(vault: Option<&Vault>, workspace: &Path) -> PathBuf {
    match vault {
        Some(vault) => vault.knowledge_dir(&crate::vault::repo_segment(workspace)),
        None => workspace.join(LEGACY_KNOWLEDGE_DIR),
    }
}

/// Folder of the knowledge base holding routing records.
pub const ROUTING_DIR: &str = "_routing";

/// File of the routing folder recording one decision per line.
pub const ROUTING_DECISIONS_FILE: &str = "decisions.jsonl";

/// At or above this score the query names an EXISTING feature: the run must
/// update that note in place.
const UPDATE_THRESHOLD: f32 = 0.78;

/// Between [`AMBIGUOUS_THRESHOLD`] and [`UPDATE_THRESHOLD`] the match is
/// plausible but not certain — the agent is handed the candidates and decides by
/// reading them, which is cheap (a few notes) and much better than either
/// silently forking the base or silently overwriting the wrong note.
const AMBIGUOUS_THRESHOLD: f32 = 0.42;

/// How many candidates a resolution reports. Enough to disambiguate, few enough
/// to keep the JSON (and the prompt that embeds it) small.
const MAX_CANDIDATES: usize = 5;

/// Soft line budget for one feature note. Past this, a note has stopped being
/// "the granularity an agent implementing a ticket needs" and started being
/// the unreadable dump the two-layer split exists to avoid — see
/// `prompt::knowledge_feature_section`'s warning, and [`BaseStats::oversized`].
pub const MAX_FEATURE_NOTE_LINES: usize = 400;

/// `<knowledge_dir>/Features`.
pub fn features_dir(knowledge_dir: &Path) -> PathBuf {
    knowledge_dir.join(FEATURES_DIR)
}

/// One feature note, as described by its own frontmatter.
///
/// Everything is optional on disk and defaulted here: a hand-written note with
/// no frontmatter at all still resolves (on its filename), because a base a
/// human can edit with a plain text editor is worth more than a strict schema.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureNote {
    pub path: PathBuf,
    /// Stable identity, and the file stem. Kebab-case, ASCII.
    pub slug: String,
    /// Human-readable feature name (`feature:` / `title:` frontmatter, else the
    /// H1, else the de-slugified stem).
    pub name: String,
    /// Other names the feature goes by — old names, English/French variants, the
    /// internal code word. Purely to make resolution hit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// `active` | `deprecated` | `planned`. Free-form; only shown in the index.
    pub status: String,
    /// Jira keys that touched this feature. Resolution matches on them, so
    /// passing a ticket id alone is enough to find the right note.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
    /// Optional grouping label (a domain / bounded context), shown in the index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// Repo-relative paths of the files that carry this feature (`files:`).
    /// What `knowledge_stale` dates the note against: `updated:` is a claim,
    /// this is what makes the claim checkable against real git history.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// `YYYY-MM-DD` (or any free-form date the author wrote) past which this
    /// note no longer describes the current design. Either field alone is
    /// enough to mark a note superseded — see [`FeatureNote::is_superseded`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
    /// Slug of the note that replaced this one. May point at a slug that does
    /// not (yet, or any longer) exist in the base — `resolve` treats that as a
    /// broken pointer, never as license to `create` a note from a dead link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    /// C5 (Lot 3, Capitalisation): `guard::scan` run over the strings this
    /// note actually gets to inject into a prompt (`name`, `aliases`,
    /// `tickets`, `status`, `area`, `slug` — never the body, which
    /// `prompt.rs` never reads), plus an `"oversized"` finding when the file
    /// exceeds `settings.knowledge.max_note_bytes`. Never suppresses the
    /// note or its metadata — `prompt.rs` frames a flagged note in
    /// `<<<UNTRUSTED_KNOWLEDGE>>>` instead of hiding it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<crate::guard::Finding>,
    /// Raw byte length of the note file on disk, as read by `parse` — what
    /// the `max_note_bytes` gate above is checked against.
    pub bytes: usize,
    /// F-4 (Lot 3, Capitalisation): mirrors the note's `aidp_guard: off`
    /// frontmatter escape hatch (see `parse_with_limit`'s local `guard_off`).
    /// The escape hatch itself stays (it serves a legitimate case — a note
    /// that documents injection patterns for real, like the `audit-securite`
    /// fixture), but it must be checkable instead of a bare doc-comment
    /// convention: `main.rs`'s `knowledge_hygiene` doctor check surfaces every
    /// note with this set, even when it has zero findings (the escape
    /// hatch's nominal case), so it can never silently disappear from
    /// `doctor` as an ordinary "clean" note.
    pub guard_off: bool,
}

impl FeatureNote {
    /// Every string this note can be recognised by. `pub(crate)`: `knowledge_gc`
    /// needs to compare notes on exactly the same handle space `resolve` scores
    /// against — that agreement is the only guarantee that what `gc` flags as a
    /// fork is the same ambiguity `resolve` would eventually confuse.
    pub(crate) fn handles(&self) -> Vec<String> {
        let mut v = vec![self.slug.replace('-', " "), self.name.clone()];
        v.extend(self.aliases.iter().cloned());
        v
    }

    /// A note is **superseded** once it carries any trace of being retired:
    /// an explicit successor (`superseded_by`), an expiry (`valid_until`), or
    /// `status: deprecated`. It still resolves (so the history stays visible
    /// and searchable) but can never again be a confident update target — see
    /// [`score`] and [`resolve`]'s `Decision::Supersede` branch.
    pub fn is_superseded(&self) -> bool {
        self.valid_until.is_some()
            || self.superseded_by.is_some()
            || self.status.eq_ignore_ascii_case(NOTE_STATUS_DEPRECATED)
    }
}

/// A frozen read of the knowledge base, captured once per run and reused by
/// every later `aidp workflow emit` of that same run (see
/// [`snapshot`], `RunState::knowledge_snapshot` and `run::ensure_knowledge_snapshot`).
///
/// LOC-44: `prompt::project_knowledge_section` used to re-read this listing
/// from disk on every emit. A `knowledge_sync__*` stage that writes the base
/// between two emits of the same run then changed the `## Project knowledge`
/// text every *unrelated* research/planning stage's prompt embeds — and
/// because the `Workflow` tool caches an `agent()` call on `(prompt, opts)`
/// verbatim, a single byte of drift there silently re-runs an already
/// completed stage on resume instead of replaying it from cache. Freezing the
/// read once and reusing it keeps those prompts byte-identical across re-emits.
///
/// The writer stages are frozen too, through [`KnowledgeSnapshot::feature_resolution`]:
/// a `knowledge: feature` stage creates the very note it resolves, so a live
/// read on the next re-emit flips its `create` into `update` and re-runs it —
/// and, through its changed summary, `plan` after it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeSnapshot {
    /// Transverse note filenames, as [`entries`] lists them.
    #[serde(default)]
    pub entries: Vec<String>,
    /// Feature notes, as [`list_with_limit`] reads them.
    #[serde(default)]
    pub features: Vec<FeatureNote>,
    /// The rendered create-or-update decision block a feature-layer writer
    /// stage embeds (`prompt::feature_resolution_block`), frozen at the same
    /// first emit. `None` when the pipeline has no feature-layer writer, or
    /// for a snapshot captured before this field existed (the prompt then
    /// falls back to a live read).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_resolution: Option<String>,
}

/// Build the frozen [`KnowledgeSnapshot`] for `dir` — the same disk read
/// `project_knowledge_section` used to perform on every emit, done once.
pub fn snapshot(dir: &Path, max_note_bytes: usize) -> KnowledgeSnapshot {
    KnowledgeSnapshot {
        entries: entries(dir),
        features: list_with_limit(dir, max_note_bytes),
        feature_resolution: None,
    }
}

/// Files in the knowledge base — the notes at its root, plus one level of
/// `<topic>/<file>` for anything filed under a subfolder — sorted, with
/// generated index notes and stage prompts dropped. Unbounded here: the
/// shared char budget in `prompt::project_knowledge_section` is what keeps a
/// large base from flooding the prompt (this list is cheap — filenames only).
pub fn entries(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(top) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut tops: Vec<PathBuf> = top.flatten().map(|e| e.path()).collect();
    tops.sort();
    for p in tops {
        let Some(name) = p
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
        else {
            continue;
        };
        if !is_note_file(&name) {
            continue;
        }
        if p.is_file() {
            out.push(name);
            continue;
        }
        // `Features/` is listed on its own, with names and aliases — folding it
        // back in here would duplicate it as a bare filename list.
        if name == FEATURES_DIR {
            continue;
        }
        let Ok(inner) = std::fs::read_dir(&p) else {
            continue;
        };
        let mut files: Vec<String> = inner
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|f| is_note_file(f))
            .collect();
        files.sort();
        for f in files {
            out.push(format!("{name}/{f}"));
        }
    }
    out
}

aidp_util::string_enum! {
    /// What a run must do with the feature it just worked on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub enum Decision {
        /// A note for this feature exists — update it in place.
        Update = "update",
        /// No note matches — create one.
        Create = "create",
        /// Several plausible notes: read the candidates and pick, or create if none
        /// is actually the same business feature.
        Ambiguous = "ambiguous",
        /// The confident match is a **superseded** note: history, not a target.
        /// Write to whatever replaced it instead — see [`FeatureNote::is_superseded`].
        Supersede = "supersede",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub slug: String,
    pub name: String,
    pub path: PathBuf,
    pub score: f32,
    /// Which query string produced this score, and how it matched.
    pub matched_on: String,
    /// C5 (Lot 3): copied from the source `FeatureNote` — lets a prompt
    /// section frame this candidate's line as `<<<UNTRUSTED_KNOWLEDGE>>>`
    /// without re-parsing the note it came from.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<crate::guard::Finding>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resolution {
    pub decision: Decision,
    /// The queries that were resolved (feature label, Jira keys, topic…).
    pub queries: Vec<String>,
    pub features_dir: PathBuf,
    /// The note to write. Set for `update` (the existing note) and for `create`
    /// (the path the new note must take, slug included) — so the agent never
    /// invents a filename. `None` only for `ambiguous`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<PathBuf>,
    /// Slug of `target`. Also set for `create`, as the suggested identity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    pub score: f32,
    /// True when every query was a bare ticket key. A `create` under those
    /// conditions is NOT evidence the feature is new — it only means no note
    /// lists that ticket yet, which is true of every ticket on its first run. The
    /// instruction then tells the caller to resolve again with the business name.
    pub weak: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<Candidate>,
    /// The retired note behind a `supersede` decision, which the run must not write.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded: Option<Candidate>,
    /// Plain-English instruction, embedded verbatim in prompts.
    pub instruction: String,
}

/// Read every feature note under `<knowledge_dir>/Features`, sorted by slug.
///
/// Generated index notes (`_*.md`), dotfiles, the stage `prompt.md` and
/// non-markdown files are skipped: only what a documenting agent wrote counts.
pub fn list(knowledge_dir: &Path) -> Vec<FeatureNote> {
    list_with_limit(knowledge_dir, DEFAULT_MAX_NOTE_BYTES)
}

/// Same as [`list`], but with an explicit `max_note_bytes` gate (see
/// [`parse_with_limit`]) — for a caller that knows the pipeline's own
/// `settings.knowledge.max_note_bytes` (currently `prompt.rs`, the same way
/// it already reads `settings.knowledge.prompt_budget_chars`).
pub fn list_with_limit(knowledge_dir: &Path, max_note_bytes: usize) -> Vec<FeatureNote> {
    let dir = features_dir(knowledge_dir);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out: Vec<FeatureNote> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            let Some(n) = p.file_name().and_then(|s| s.to_str()) else {
                return false;
            };
            is_note_file(n) && p.extension().and_then(|s| s.to_str()) == Some("md")
        })
        .filter_map(|p| parse_with_limit(&p, max_note_bytes))
        .collect();
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

/// C5 (Lot 3, Capitalisation): default for `settings.knowledge.max_note_bytes`
/// (declared in `pipeline.schema.json`) — a note file over this size is
/// flagged `oversized` (never truncated). [`parse`] uses this default; a
/// caller that knows the pipeline's own setting should call
/// [`parse_with_limit`] instead.
pub const DEFAULT_MAX_NOTE_BYTES: usize = 65536;

/// Parse one feature note; a malformed or frontmatter-less file degrades to filename-only
/// identity. `None`, with a warning, when the file cannot be read.
pub fn parse(path: &Path) -> Option<FeatureNote> {
    parse_with_limit(path, DEFAULT_MAX_NOTE_BYTES)
}

/// [`parse`], with an explicit file-size gate. Runs `guard::scan` (C5) over
/// the strings this note actually gets to inject into a prompt — `name`,
/// `aliases`, `tickets`, `status`, `area`, `slug` — and NEVER over the body:
/// `prompt.rs` never reads a note's body into a prompt, so scanning it would
/// be a false perimeter, and it would put a multi-KB scan on `resolve`'s hot
/// path for nothing. `aidp_guard: off` in the frontmatter (set by a human
/// only — never generated by a pipeline stage) skips the pattern scan for a
/// note that legitimately documents injection patterns as its own content;
/// it does NOT skip the size gate, which is an orthogonal prompt-budget
/// concern.
pub fn parse_with_limit(path: &Path, max_note_bytes: usize) -> Option<FeatureNote> {
    let text = std::fs::read_to_string(path)
        .inspect_err(|error| {
            tracing::warn!(%error, path = %path.display(), "unreadable feature note left out")
        })
        .ok()?;
    let fm = frontmatter(&text);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("feature")
        .to_string();

    let slug = fm_str(&fm, "slug")
        .map(|s| slugify(&s))
        .unwrap_or_else(|| slugify(&stem));
    let name = fm_str(&fm, "feature")
        .or_else(|| fm_str(&fm, "title"))
        .or_else(|| h1(&text))
        .unwrap_or_else(|| stem.replace('-', " "));
    let aliases = fm_list(&fm, "aliases");
    let status = fm_str(&fm, "status").unwrap_or_else(|| "active".into());
    let tickets: Vec<String> = fm_list(&fm, "tickets")
        .into_iter()
        .map(|t| t.to_uppercase())
        .collect();
    let area = fm_str(&fm, "area");

    let guard_off = fm_str(&fm, "aidp_guard")
        .map(|v| v.eq_ignore_ascii_case("off"))
        .unwrap_or(false);
    let mut findings = if guard_off {
        Vec::new()
    } else {
        let injected = [
            name.as_str(),
            &aliases.join(", "),
            &tickets.join(", "),
            status.as_str(),
            area.as_deref().unwrap_or(""),
            slug.as_str(),
        ]
        .join("\n");
        crate::guard::scan(&injected)
    };
    if text.len() > max_note_bytes {
        findings.push(crate::guard::Finding {
            label: OVERSIZED_LABEL.to_string(),
            sev: crate::guard::Sev::High,
        });
    }

    Some(FeatureNote {
        path: path.to_path_buf(),
        slug,
        name,
        aliases,
        status,
        tickets,
        updated: fm_str(&fm, "updated"),
        area,
        files: fm_list(&fm, "files"),
        valid_until: fm_str(&fm, "valid_until"),
        superseded_by: fm_str(&fm, "superseded_by"),
        bytes: text.len(),
        findings,
        guard_off,
    })
}

/// Decide, for `queries` (a feature label, a Jira key list, a topic — anything
/// naming the business capability a run touched), whether to update an existing
/// feature note or create a new one.
///
/// Scoring, per (query, note) pair, best wins:
///   * `1.00` — the query IS one of the note's handles (slug / name / alias);
///   * `0.95` — the query is a Jira key listed in the note's `tickets:`;
///   * else the best of the Dice coefficient over word sets and (for
///     multi-word queries only) `0.9 × containment` — so "auto exclusion"
///     resolves to "Auto-exclusion temporaire du joueur", while a single bare
///     word like "player" lands in the ambiguous band instead of hijacking
///     "Player limits".
pub fn resolve(knowledge_dir: &Path, queries: &[String]) -> Resolution {
    let notes = list(knowledge_dir);
    resolve_within(knowledge_dir, &notes, queries)
}

/// Same as [`resolve`], but takes an already-listed `notes` slice instead of
/// re-listing (and re-parsing) the whole knowledge base — callers that already
/// hold the list (e.g. `prompt.rs::project_knowledge_section`, which needs it
/// for other sections too) should use this to avoid a second full scan.
pub fn resolve_within(
    knowledge_dir: &Path,
    notes: &[FeatureNote],
    queries: &[String],
) -> Resolution {
    let dir = features_dir(knowledge_dir);
    let qs: Vec<String> = queries
        .iter()
        .flat_map(|q| q.split(&[',', ';'][..]))
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty())
        .collect();

    let ranking = rank_notes(notes, &qs);
    let top = ranking.candidates.first().map(|c| c.score).unwrap_or(0.0);

    // A run whose only identifier is `PIXEL-1234` cannot be matched by name: the
    // business feature is named in the ticket, which `aidp` does not read. Say so
    // rather than letting a confident-looking `create` fork the base.
    let weak = !qs.is_empty() && qs.iter().all(|q| is_ticket_key(q));

    // A note that would have earned a confident UPDATE on its raw score, but
    // is marked superseded, is redirected rather than either silently updated
    // (it is history) or silently treated as ambiguous (the match is real).
    let supersede_source = ranking
        .raw_top
        .filter(|_| ranking.raw_top_score >= UPDATE_THRESHOLD)
        .filter(|n| n.is_superseded());

    let verdict = decide(&dir, notes, &qs, supersede_source, &ranking.candidates);
    let instruction = instruction_for(&verdict, supersede_source, weak, ranking.candidates.len());

    // `score` reports the confidence behind the DECISION actually taken. For
    // `Supersede` that is the superseded note's own (already-halved) score,
    // not whatever unrelated note happens to rank first by post score — the
    // whole point of `1.00 × 0.5 = 0.50` is that it describes THIS note.
    let score_out = match verdict.decision {
        Decision::Supersede => round2(ranking.raw_top_score * 0.5),
        _ => round2(top),
    };

    let superseded = supersede_source
        .filter(|_| verdict.decision == Decision::Supersede)
        .map(|old| Candidate {
            slug: old.slug.clone(),
            name: old.name.clone(),
            path: old.path.clone(),
            score: score_out,
            matched_on: ranking.raw_top_how,
            findings: old.findings.clone(),
        });

    Resolution {
        decision: verdict.decision,
        queries: qs,
        features_dir: dir,
        target: verdict.target,
        slug: verdict.slug,
        score: score_out,
        weak,
        candidates: ranking.candidates,
        superseded,
        instruction,
    }
}

/// Scores every note against the queries.
fn rank_notes<'a>(notes: &'a [FeatureNote], qs: &[String]) -> NoteRanking<'a> {
    // Single pass over `notes`: derives both the POST-penalty candidates
    // (what a reader actually sees, and what drives Update/Ambiguous/Create
    // below) and a SEPARATE, un-truncated top on RAW (pre-supersede-penalty)
    // scores — `score_raw` is called once per (note, query) and both values
    // (the superseded-discounted post score and the raw score) are derived
    // from that single call, instead of each re-running its own loop over
    // the same notes.
    //
    // The raw top must not be derived from `candidates`: a superseded note's
    // raw match can be the single best in the whole base (raw 1.00) while its
    // discounted post score (0.50) ranks *below* some unrelated note's
    // ordinary, undiscounted score (e.g. 0.57 from partial word overlap) —
    // exactly the case where the superseded note would otherwise vanish from
    // consideration even though it is precisely the one `resolve` must catch.
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut raw_top_score = 0.0f32;
    let mut raw_top: Option<&FeatureNote> = None;
    let mut raw_top_how = String::new();

    for n in notes.iter() {
        let mut best_raw = 0.0f32;
        let mut best_post = 0.0f32;
        let mut how = String::new();
        for q in qs {
            let (raw, reason) = score_raw(q, n);
            let post = if n.is_superseded() { raw * 0.5 } else { raw };
            if raw > best_raw {
                best_raw = raw;
            }
            if post > best_post {
                best_post = post;
                let reason = if n.is_superseded() {
                    "superseded"
                } else {
                    reason
                };
                how = format!("{q} → {reason}");
            }
        }
        let wins_tie = best_raw >= raw_top_score
            && !n.is_superseded()
            && raw_top.is_some_and(FeatureNote::is_superseded);
        if best_raw > raw_top_score || wins_tie {
            raw_top_score = best_raw;
            raw_top = Some(n);
            raw_top_how.clone_from(&how);
        }
        if best_post > 0.0 {
            candidates.push(Candidate {
                slug: n.slug.clone(),
                name: n.name.clone(),
                path: n.path.clone(),
                score: round2(best_post),
                matched_on: how,
                findings: n.findings.clone(),
            });
        }
    }
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates.truncate(MAX_CANDIDATES);
    NoteRanking {
        candidates,
        raw_top,
        raw_top_score,
        raw_top_how,
    }
}

/// Picks the decision and the note to write from the ranked candidates.
fn decide(
    dir: &Path,
    notes: &[FeatureNote],
    qs: &[String],
    supersede_source: Option<&FeatureNote>,
    candidates: &[Candidate],
) -> ResolutionVerdict {
    let top = candidates.first().map(|c| c.score).unwrap_or(0.0);
    let decision;
    let target;
    let slug;
    let mut broken_pointer: Option<String> = None;

    if let Some(old) = supersede_source {
        match successor(notes, old) {
            Successor::Current(new_note) => {
                decision = Decision::Supersede;
                target = Some(new_note.path.clone());
                slug = Some(new_note.slug.clone());
            }
            // Retired with no successor: treat the replacement as a new note.
            Successor::Retired => {
                decision = Decision::Supersede;
                let s = free_slug(dir, notes, suggest_slug(qs));
                target = Some(dir.join(format!("{s}.md")));
                slug = Some(s);
            }
            // A dangling `superseded_by` is an authoring mistake, not evidence of a new
            // feature: never let it fall through to `create`.
            Successor::Missing(last, by) => {
                decision = Decision::Ambiguous;
                target = None;
                slug = None;
                broken_pointer = Some(format!(
                    "`{}` claims it is superseded by `{by}`, but no note with that slug exists in this base — the pointer is broken. This is NOT evidence of a new feature: do not create a note from a dead link. Fix `superseded_by` on `{}`, or read the closest candidates below and decide by hand.",
                    last.slug, last.slug
                ));
            }
            Successor::Cycle(last) => {
                decision = Decision::Ambiguous;
                target = None;
                slug = None;
                broken_pointer = Some(format!(
                    "The `superseded_by` chain of `{}` loops back on itself at `{}`. This is NOT evidence of a new feature: do not create a note. Fix `superseded_by` on `{}`, or read the closest candidates below and decide by hand.",
                    old.slug, last.slug, last.slug
                ));
            }
        }
    } else if top >= UPDATE_THRESHOLD {
        let c = candidates.first().expect("update implies a candidate");
        decision = Decision::Update;
        target = Some(c.path.clone());
        slug = Some(c.slug.clone());
    } else if top >= AMBIGUOUS_THRESHOLD {
        decision = Decision::Ambiguous;
        target = None;
        slug = None;
    } else {
        decision = Decision::Create;
        let s = free_slug(dir, notes, suggest_slug(qs));
        target = Some(dir.join(format!("{s}.md")));
        slug = Some(s);
    }
    ResolutionVerdict {
        decision,
        target,
        slug,
        broken_pointer,
    }
}

/// What the agent is told to do about the verdict.
fn instruction_for(
    verdict: &ResolutionVerdict,
    supersede_source: Option<&FeatureNote>,
    weak: bool,
    candidate_count: usize,
) -> String {
    let path_of = |o: &Option<PathBuf>| {
        o.as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    };
    if let Some(broken) = &verdict.broken_pointer {
        broken.clone()
    } else {
        match verdict.decision {
            Decision::Update => format!(
                "This is an EXISTING feature. Update `{}` in place — do not create another note for it.",
                path_of(&verdict.target)
            ),
            Decision::Supersede => {
                let old = supersede_source.expect("Supersede implies a superseded source note");
                let until = old.valid_until.as_deref().unwrap_or("date inconnue");
                let new_path = path_of(&verdict.target);
                format!(
                    "`{old_slug}` est supersedee par `{new_path}` depuis `{until}`. Ecris dans `{new_path}`. Ne modifie ni ne supprime `{old_slug}` : c'est la trace de comment ca marchait avant.",
                    old_slug = old.slug,
                )
            }
            Decision::Create if weak => format!(
                "INCONCLUSIVE: the only identifier available was a ticket key, and no note lists it — which is true of every ticket the first time it is worked on. This is NOT evidence the feature is new. Find the business name of the feature in the ticket, then run `aidp knowledge resolve --name \"<that name>\"` and obey THAT decision. Create `{}` only if the second lookup also says create — and name it after the feature, not after the ticket.",
                path_of(&verdict.target)
            ),
            Decision::Create => format!(
                "No existing note matches: this is a NEW feature. Create `{}`.",
                path_of(&verdict.target)
            ),
            Decision::Ambiguous => format!(
                "{} note(s) look close but none matches confidently. READ them, then either update the one that is the same business feature or create a new note if none is.",
                candidate_count
            ),
        }
    }
}

/// Where the `superseded_by` chain of a retired note ends.
enum Successor<'a> {
    Current(&'a FeatureNote),
    Retired,
    Missing(&'a FeatureNote, &'a str),
    Cycle(&'a FeatureNote),
}

fn successor<'a>(notes: &'a [FeatureNote], old: &'a FeatureNote) -> Successor<'a> {
    let mut seen = BTreeSet::from([old.slug.as_str()]);
    let mut note = old;
    while note.is_superseded() {
        let Some(by) = note.superseded_by.as_deref() else {
            return Successor::Retired;
        };
        let by_slug = slugify(by);
        let Some(next) = notes.iter().find(|n| n.slug == by_slug) else {
            return Successor::Missing(note, by);
        };
        if !seen.insert(next.slug.as_str()) {
            return Successor::Cycle(note);
        }
        note = next;
    }
    Successor::Current(note)
}

/// Transverse notes at the base root (`architecture.md`, `domain.md`, …), by
/// filename. Excludes generated notes, run residue and the `Features/` folder.
pub fn root_notes(knowledge_dir: &Path) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(knowledge_dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| is_note_file(n))
        .collect();
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// Base-wide health
// ---------------------------------------------------------------------------

/// Base-wide health metrics: how big the base is, and its two structural
/// warning signs — a note that has outgrown [`MAX_FEATURE_NOTE_LINES`], and a
/// **fork**: two (or more) notes whose handles collide (see
/// [`FeatureNote::handles`]), which is the failure mode the module docs name
/// (`auto-exclusion.md` / `autoexclusion.md` / `auto-exclusion-v2.md`).
///
/// `without_files` is the adoption count for the `files:` key (see
/// [`crate::knowledge_stale`]): a note without it can never be checked for
/// staleness, so a large count here means the peremption check is mostly
/// blind.
#[derive(Debug, Clone, Serialize)]
pub struct BaseStats {
    pub features: usize,
    pub root_notes: usize,
    pub total_bytes: u64,
    /// `(slug, line count)`, only when the count exceeds [`MAX_FEATURE_NOTE_LINES`].
    pub oversized: Vec<(String, usize)>,
    /// Each inner `Vec` is a group of 2+ slugs sharing a handle once
    /// normalized — see [`FeatureNote::handles`] and [`normalize`].
    pub colliding_handles: Vec<Vec<String>>,
    pub without_files: usize,
}

/// One `list()` (already the cost every caller of this module pays) plus one
/// `read_to_string` per feature note, to count bytes/lines and detect handle
/// collisions. No other I/O.
pub fn stats(knowledge_dir: &Path) -> BaseStats {
    let features = list(knowledge_dir);
    let root = root_notes(knowledge_dir);

    let mut total_bytes: u64 = 0;
    let mut oversized: Vec<(String, usize)> = Vec::new();
    let mut without_files = 0usize;

    for f in &features {
        let text = std::fs::read_to_string(&f.path).unwrap_or_default();
        total_bytes += text.len() as u64;
        let lines = text.matches('\n').count();
        if lines > MAX_FEATURE_NOTE_LINES {
            oversized.push((f.slug.clone(), lines));
        }
        if f.files.is_empty() {
            without_files += 1;
        }
    }
    for name in &root {
        if let Ok(text) = std::fs::read_to_string(knowledge_dir.join(name)) {
            total_bytes += text.len() as u64;
        }
    }

    BaseStats {
        features: features.len(),
        root_notes: root.len(),
        total_bytes,
        oversized,
        colliding_handles: colliding_handles(&features),
        without_files,
    }
}

/// Groups of 2+ slugs whose [`FeatureNote::handles`] collide once
/// [`normalize`]d — the cheap, exact-match half of fork detection. (The
/// richer near-duplicate detector — Jaccard over tokens, shared tickets — is
/// `crate::knowledge_gc::report`'s job; this one is just what a base-size
/// summary can afford to compute on every `list()`.)
fn colliding_handles(features: &[FeatureNote]) -> Vec<Vec<String>> {
    let mut by_handle: std::collections::BTreeMap<String, BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for f in features {
        for h in f.handles() {
            let key = normalize(&h);
            if key.is_empty() {
                continue;
            }
            by_handle.entry(key).or_default().insert(f.slug.clone());
        }
    }
    let mut groups: Vec<Vec<String>> = by_handle
        .into_values()
        .filter(|slugs| slugs.len() > 1)
        .map(|slugs| slugs.into_iter().collect())
        .collect();
    groups.sort();
    groups
}

// ---------------------------------------------------------------------------
// Scoring
// ---------------------------------------------------------------------------

fn score_raw(query: &str, note: &FeatureNote) -> (f32, &'static str) {
    let qn = normalize(query);
    if qn.is_empty() {
        return (0.0, "");
    }
    for h in note.handles() {
        if normalize(&h) == qn {
            return (1.0, "exact name/alias/slug");
        }
    }
    if is_ticket_key(query)
        && note
            .tickets
            .iter()
            .any(|t| t.eq_ignore_ascii_case(query.trim()))
    {
        return (0.95, "listed in tickets:");
    }
    let qt = tokens(&qn);
    if qt.is_empty() {
        return (0.0, "");
    }
    let mut best = 0.0f32;
    let mut reason = "word overlap";
    for h in note.handles() {
        let ht = tokens(&normalize(&h));
        if ht.is_empty() {
            continue;
        }
        let inter = qt.intersection(&ht).count() as f32;
        if inter == 0.0 {
            continue;
        }
        let dice = 2.0 * inter / (qt.len() as f32 + ht.len() as f32);
        // Containment ("auto exclusion" ⊂ "auto exclusion temporaire joueur")
        // only counts for multi-word queries: one shared word is not evidence
        // that two features are the same feature.
        let contained = if qt.len() >= 2 {
            0.9 * (inter / qt.len() as f32)
        } else {
            0.0
        };
        let s = dice.max(contained);
        if s > best {
            best = s;
            reason = if contained >= dice {
                "query words contained in name"
            } else {
                "word overlap"
            };
        }
    }
    (best, reason)
}

/// Slug for a note that does not exist yet: the first query that is not a bare
/// ticket key (a note named `pixel-1234.md` would be useless), else the key.
fn suggest_slug(queries: &[String]) -> String {
    let pick = queries
        .iter()
        .find(|q| !is_ticket_key(q))
        .or_else(|| queries.first())
        .map(|s| s.as_str())
        .unwrap_or("feature");
    let s = slugify(pick);
    if s.is_empty() {
        "feature".into()
    } else {
        s
    }
}

/// `base`, suffixed `-v2`, `-v3`... while a note of the base already uses that file name.
fn free_slug(dir: &Path, notes: &[FeatureNote], base: String) -> String {
    let taken = |slug: &str| {
        let on_disk = dir.join(format!("{slug}.md")).exists();
        on_disk
            || notes.iter().any(|note| {
                note.path
                    .file_stem()
                    .is_some_and(|stem| stem.eq_ignore_ascii_case(slug))
            })
    };
    let mut slug = base.clone();
    let mut version = 2;
    while taken(&slug) {
        slug = format!("{base}-v{version}");
        version += 1;
    }
    slug
}

/// `PIXEL-1234`, `ABC-7`. Uppercase project key, dash, digits.
pub fn is_ticket_key(s: &str) -> bool {
    let s = s.trim();
    let Some((k, n)) = s.split_once('-') else {
        return false;
    };
    !k.is_empty()
        && k.chars().all(|c| c.is_ascii_alphanumeric())
        && k.chars().any(|c| c.is_ascii_alphabetic())
        && k == k.to_uppercase()
        && !n.is_empty()
        && n.chars().all(|c| c.is_ascii_digit())
}

/// Whether a file of a knowledge base is a note: not hidden, generated, or written by a run stage.
pub(crate) fn is_note_file(name: &str) -> bool {
    !name.starts_with('.')
        && !name.starts_with(NOTE_PREFIX)
        && name != "prompt.md"
        && name != SCOPE_JSON_FILE
}

/// Kebab-case ASCII identity: accents folded, everything else collapsed to `-`.
pub fn slugify(s: &str) -> String {
    aidp_util::slug::slug(&normalize(s), usize::MAX)
}

/// Rejects a caller-supplied slug that could escape `features_dir` when
/// spliced into a path. Delegates to [`crate::safe_name::check`], which
/// refuses separators, `:` (a drive-relative `C:evil` on Windows), `..`,
/// a leading `_`/`.`, control characters, reserved device names, and anything
/// that is not a single plain path component (LOC-27).
/// Deliberately NOT `slugify(value) == value` — that would also reject
/// pre-existing, legitimately hand-named slugs that never went through
/// `slugify`.
pub fn validate_slug(value: &str) -> Result<(), String> {
    crate::safe_name::check("slug", value).map_err(|e| e.to_string())
}

/// Path of the feature note `<slug>.md` under `knowledge_dir`'s Features dir,
/// after validating `slug` and asserting — defense in depth — that the joined
/// path's parent is exactly the Features dir.
pub fn feature_note_path(knowledge_dir: &Path, slug: &str) -> Result<PathBuf, String> {
    validate_slug(slug)?;
    let dir = features_dir(knowledge_dir);
    let path = dir.join(format!("{slug}.md"));
    if path.parent() != Some(dir.as_path()) {
        return Err(format!("slug `{slug}` escapes the Features directory"));
    }
    Ok(path)
}

/// Lowercase, accents folded to ASCII, everything non-alphanumeric collapsed to
/// a single space. Accents matter here: "auto-exclusion" and "Auto Exclusión"
/// must land on the same key, and a French knowledge base is full of them.
pub(crate) fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.to_lowercase().chars() {
        match aidp_util::text::fold_accent(c) {
            Some(plain) => out.push_str(plain),
            None if c == 'ß' => out.push_str("ss"),
            None if c.is_ascii_alphanumeric() => out.push(c),
            None => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Content words of a normalized string. Stopwords (FR + EN) and one-character
/// tokens are dropped, so "gestion de la limite de depot" and "limite depot"
/// share the same two meaningful words.
pub(crate) fn tokens(normalized: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "le",
        "la",
        "les",
        "un",
        "une",
        "des",
        "du",
        "de",
        "d",
        "et",
        "ou",
        "au",
        "aux",
        "en",
        "par",
        "pour",
        "sur",
        "dans",
        "avec",
        "sans",
        "the",
        "a",
        "an",
        "of",
        "and",
        "or",
        "to",
        "for",
        "on",
        "in",
        "with",
        "service",
        "feature",
        "gestion",
        "management",
    ];
    normalized
        .split_whitespace()
        .filter(|t| t.len() > 1 && !STOP.contains(t))
        .map(|t| t.to_string())
        .collect()
}

fn round2(f: f32) -> f32 {
    (f * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// Frontmatter
// ---------------------------------------------------------------------------

type Fm = serde_yaml::Mapping;

/// The leading `---` … `---` YAML block, or an empty mapping. Tolerant: a note
/// whose frontmatter does not parse is treated as having none.
fn frontmatter(text: &str) -> Fm {
    let Some((yaml, _)) = split_frontmatter(text) else {
        return Fm::new();
    };
    serde_yaml::from_str::<serde_yaml::Value>(yaml)
        .ok()
        .and_then(|v| match v {
            serde_yaml::Value::Mapping(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

fn fm_get<'a>(fm: &'a Fm, key: &str) -> Option<&'a serde_yaml::Value> {
    fm.get(serde_yaml::Value::String(key.to_string()))
}

fn fm_str(fm: &Fm, key: &str) -> Option<String> {
    match fm_get(fm, key)? {
        serde_yaml::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// A frontmatter field that may be a YAML list or a single scalar — both forms
/// occur in hand-written notes, and rejecting one of them would silently lose
/// aliases.
fn fm_list(fm: &Fm, key: &str) -> Vec<String> {
    match fm_get(fm, key) {
        Some(serde_yaml::Value::Sequence(seq)) => seq
            .iter()
            .filter_map(|v| match v {
                serde_yaml::Value::String(s) => Some(s.trim().to_string()),
                serde_yaml::Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect(),
        Some(serde_yaml::Value::String(s)) => aidp_util::text::comma_list(s)
            .map(|p| p.trim_matches(['[', ']', '"', '\'']).to_string())
            .filter(|p| !p.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn h1(text: &str) -> Option<String> {
    text.lines()
        .find(|l| l.starts_with("# "))
        .map(|l| l[2..].trim().to_string())
        .filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------
// Supersede: frontmatter rewrite
// ---------------------------------------------------------------------------

/// Rewrite `text`'s frontmatter to mark the note superseded, upserting
/// `status: deprecated`, `valid_until: <today>`, `superseded_by: <by>` and
/// (only when `reason` is given) `supersede_reason: <reason>`.
///
/// Deliberately a **line-by-line upsert**, never a `serde_yaml`
/// parse-then-re-serialize round trip: this base is an Obsidian vault a human
/// edits by hand, and a round trip would silently drop or reorder any key it
/// does not itself understand — [`FeatureNote`] already treats unknown keys as
/// none of its business, but this function must not erase them either. Every
/// line that is not one of the four keys above is copied through byte for
/// byte, at its original position. The public CLI surface (`aidp knowledge
/// supersede`) is the sole caller — see `rust/crates/aidp-cli/src/main.rs`,
/// which this module cannot depend on.
pub fn supersede_frontmatter(text: &str, by: &str, reason: Option<&str>, today: &str) -> String {
    let mut wants: Vec<(&str, String)> = vec![
        ("status", NOTE_STATUS_DEPRECATED.to_string()),
        ("valid_until", today.to_string()),
        ("superseded_by", yaml_str(by)),
    ];
    if let Some(r) = reason {
        wants.push(("supersede_reason", yaml_str(r)));
    }

    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let fields: Vec<(&str, &str)> = wants
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    // Absent, or opened but never closed: too malformed to upsert safely.
    upsert_frontmatter(text, &fields).unwrap_or_else(|| {
        let body = aidp_util::text::strip_bom(text);
        prepend_frontmatter(&wants, body, newline)
    })
}

/// A note with no parsable frontmatter block still gets one: `resolve` already
/// treats a frontmatter-less file as a note (identity from the filename), so
/// `supersede` must be able to mark it superseded too, instead of silently
/// doing nothing.
fn prepend_frontmatter(wants: &[(&str, String)], body: &str, newline: &str) -> String {
    let mut out = format!("---{newline}");
    for (k, v) in wants {
        out.push_str(&format!("{k}: {v}{newline}"));
    }
    out.push_str(&format!("---{newline}{newline}"));
    out.push_str(body);
    out
}

#[cfg(test)]
#[path = "../tests/unit/knowledge_core_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/knowledge_tests.rs"]
mod regression_tests;
