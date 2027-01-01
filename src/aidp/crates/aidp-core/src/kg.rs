//! Knowledge graph (Graphify) configuration, run-state types, and the
//! in-process `ensure` step.
//!
//! Unlike v3 — which split this across the separate `aidp-graph-ensure`,
//! `aidp-run-init` and `aidp-render-task-prompt` binaries and shuttled paths
//! between them via CLI flags — v4 is a single `aidp` binary. So the build is a
//! plain library function ([`ensure`]) called from [`crate::run::init`], the
//! result lands directly in `RunState.knowledge_graph`, and the prompt renderer
//! reads it straight off `&RunState` (see `crate::prompt`). No helper binary.
//!
//! Contract: **non-blocking**. Whatever happens (graphify missing, crash, stale
//! cache, disabled), the run proceeds. A `failed` status simply means no graph
//! paths get injected into Task prompts, so sub-agents fall back to Grep/Read.
//!
//! Mirrors `settings.knowledge_graph` in `schema/pipeline.schema.json` and the
//! optional top-level `knowledge_graph` block in `schema/run-state.schema.json`.

use aidp_util::env::GRAPHIFY_BIN_ENV;
use aidp_util::paths::to_forward_slashes;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::bounded_process::finish_within;
use crate::clock::{Clock, SystemClock};
use crate::models::constants::kg::{
    CODE_ONLY_FLAG, EXCLUDE_FLAG, GRAPHIFY_BUILD_TIMEOUT, GRAPH_HTML_FILE, GRAPH_JSON_FILE,
    GRAPH_REPORT_FILE, OUTPUT_FLAG,
};
use crate::{models::process::ProcessSpec, process_runner::ProcessRunner};

aidp_util::string_enum! {
    /// Cache freshness policy for the workspace knowledge graph.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
    pub enum Refresh {
        /// Reuse the cache when no tracked file is newer than `graph.json`, else rebuild.
        Lazy = "lazy",
        /// Rebuild the graph every run (slow but always fresh).
        Always = "always",
        /// Use an existing graph as-is and NEVER call `graphify` — no build, ever. The
        /// default: if a usable graph is present it is injected, otherwise the run
        /// falls back to Grep/Read. The graph is an opt-in artefact the caller builds
        /// or commits out-of-band, not something a run builds on the fly.
        #[default]
        Never = "never",
    }
}

/// Default exclude globs applied when `settings.knowledge_graph.exclude` is
/// omitted. Mirrors the `default` block in `schema/pipeline.schema.json`.
///
/// v4 keeps run artefacts under `.aidp/pipelines/<run_id>/` (v3 used
/// `.cursor/pipelines/*/`), so `.aidp/**` replaces the legacy patterns.
pub fn default_exclude() -> Vec<String> {
    vec![
        ".aidp/**".to_string(),
        "graphify-out/**".to_string(),
        "node_modules/**".to_string(),
        ".git/**".to_string(),
        "dist/**".to_string(),
        "build/**".to_string(),
        "target/**".to_string(),
        "out/**".to_string(),
        ".next/**".to_string(),
        ".venv/**".to_string(),
        "venv/**".to_string(),
        "__pycache__/**".to_string(),
    ]
}

fn default_cache_dir() -> String {
    "graphify-out".to_string()
}

fn default_graphify_bin() -> String {
    "graphify".to_string()
}

fn default_code_only() -> bool {
    true
}

/// Pipeline-level Graphify settings. Lives under `settings.knowledge_graph`.
///
/// All fields are optional in the YAML; serde defaults pick up the same values
/// the JSON Schema documents. `deny_unknown_fields` catches typos early — same
/// convention as the rest of the pipeline types.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeGraphSettings {
    #[serde(default)]
    pub enabled: bool,

    #[serde(default = "default_cache_dir")]
    pub cache_dir: String,

    #[serde(default)]
    pub refresh: Refresh,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<String>,

    #[serde(default = "default_exclude")]
    pub exclude: Vec<String>,

    #[serde(default = "default_code_only")]
    pub code_only: bool,

    #[serde(default = "default_graphify_bin")]
    pub graphify_bin: String,
}

impl Default for KnowledgeGraphSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            cache_dir: default_cache_dir(),
            refresh: Refresh::Never,
            include: Vec::new(),
            exclude: default_exclude(),
            code_only: default_code_only(),
            graphify_bin: default_graphify_bin(),
        }
    }
}

impl KnowledgeGraphSettings {
    /// True when the orchestrator should actually shell out to `graphify`.
    pub fn should_run(&self) -> bool {
        self.enabled
    }
}

aidp_util::string_enum! {
    /// One of the four terminal states. Never `running` — by construction `ensure`
    /// either produces a usable cache (`fresh` / `reused`), declines (`skipped`),
    /// or could not produce one (`failed`).
    #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
    pub enum KnowledgeGraphStatus {
        /// Newly built by this run.
        Fresh = "fresh",
        /// Lazy cache hit — reused an existing graph.json.
        Reused = "reused",
        /// `refresh = never` and no cache, or the graph was disabled.
        Skipped = "skipped",
        /// Build attempted but errored (graphify missing, crash, ...). Pipeline keeps going.
        Failed = "failed",
    }
}

/// Run-state snapshot of the knowledge graph. Persisted at
/// the `knowledge_graph` field of the run state by [`crate::run::init`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KnowledgeGraphState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_json: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_report: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_html: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_dir: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_at: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files_indexed: Option<u64>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub communities: Option<u64>,

    pub status: KnowledgeGraphStatus,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_kind: Option<KgFailureKind>,
}

/// Why a knowledge-graph build failed, so callers branch on a value, not on message text.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KgFailureKind {
    /// A `graphify_bin` or `cache_dir` setting was refused by the containment checks.
    ContainmentRefused,
    /// The graphify binary could not be found.
    BinaryMissing,
    /// The build outlived its time limit and was stopped.
    TimedOut,
    #[default]
    Other,
}

impl KnowledgeGraphState {
    /// Constructor for a clean decline (graph disabled / no cache under `never`).
    pub fn skipped(reason: impl Into<String>) -> Self {
        Self::bare(KnowledgeGraphStatus::Skipped, Some(reason.into()))
    }

    /// Constructor for non-fatal build failures.
    pub fn failed(reason: impl Into<String>) -> Self {
        Self::bare(KnowledgeGraphStatus::Failed, Some(reason.into()))
    }

    /// Constructor for a failure carrying its typed cause.
    pub fn failed_with_kind(reason: impl Into<String>, kind: KgFailureKind) -> Self {
        let mut state = Self::failed(reason);
        state.failure_kind = Some(kind);
        state
    }

    /// The reason of a failure that must abort the init: a containment refusal.
    pub fn containment_refusal(&self) -> Option<String> {
        if self.status != KnowledgeGraphStatus::Failed {
            return None;
        }
        match self.failure_kind {
            Some(KgFailureKind::ContainmentRefused) => self.reason.clone(),
            _ => None,
        }
    }

    fn bare(status: KnowledgeGraphStatus, reason: Option<String>) -> Self {
        Self {
            graph_json: None,
            graph_report: None,
            graph_html: None,
            cache_dir: None,
            built_at: None,
            files_indexed: None,
            communities: None,
            status,
            reason,
            failure_kind: None,
        }
    }

    /// True when the prompt renderer should hand the graph paths to sub-agents.
    /// Any usable cache counts — including a `skipped` reuse under
    /// `refresh = never` (committed graph). Only `failed` (no paths) is excluded.
    pub fn has_graph(&self) -> bool {
        self.graph_json.is_some() || self.graph_report.is_some()
    }
}

/// Build or refresh the workspace knowledge graph and return its run-state
/// snapshot. Never panics; never returns an `Err` — failures are encoded as
/// `status = failed`. See module docs for the non-blocking contract.
pub fn ensure(
    settings: &KnowledgeGraphSettings,
    workspace_root: &Path,
    vault_root: Option<&Path>,
) -> KnowledgeGraphState {
    ensure_with(
        settings,
        workspace_root,
        vault_root,
        &SystemClock,
        &*crate::host_runner::current(),
    )
}

/// [`ensure`], taking `built_at` from `clock` and spawning `graphify` through
/// `runner` instead of reading the wall clock and `std::process::Command`
/// directly.
pub fn ensure_with(
    settings: &KnowledgeGraphSettings,
    workspace_root: &Path,
    vault_root: Option<&Path>,
    clock: &dyn Clock,
    runner: &dyn ProcessRunner,
) -> KnowledgeGraphState {
    let bin = match graphify_program(&settings.graphify_bin) {
        Ok(b) => b,
        Err(reason) => {
            return KnowledgeGraphState::failed_with_kind(reason, KgFailureKind::ContainmentRefused)
        }
    };
    let cache_dir = match resolve_cache_dir(workspace_root, &settings.cache_dir) {
        Ok(d) => d,
        Err(reason) => {
            return KnowledgeGraphState::failed_with_kind(reason, KgFailureKind::ContainmentRefused)
        }
    };

    // Create the cache dir up front so `graphify --output` has a target and the
    // lazy freshness walk has a stable reference point.
    if let Err(e) = std::fs::create_dir_all(&cache_dir) {
        return KnowledgeGraphState::failed(format!(
            "failed to create cache dir {}: {e}",
            cache_dir.display()
        ));
    }

    let graph_json = cache_dir.join(GRAPH_JSON_FILE);
    let cache_present = graph_json.is_file();

    let excludes = excluded_globs(settings, workspace_root, &cache_dir, vault_root);

    let invalid = invalid_globs(&settings.include, &excludes);
    let mut state = match settings.refresh {
        Refresh::Never => never_refreshed(&cache_dir),
        Refresh::Lazy
            if cache_present
                && graph_is_usable(&graph_json)
                && cache_is_fresh(
                    &graph_json,
                    workspace_root,
                    &settings.include,
                    &excludes,
                    settings.code_only,
                ) =>
        {
            reused_graph(&cache_dir, KnowledgeGraphStatus::Reused, None)
        }
        Refresh::Lazy | Refresh::Always => run_graphify(
            &bin,
            workspace_root,
            &cache_dir,
            settings.code_only,
            &excludes,
            clock,
            runner,
            GRAPHIFY_BUILD_TIMEOUT,
        ),
    };
    if !invalid.is_empty() {
        let reasons: Vec<String> = state.reason.into_iter().chain(invalid).collect();
        state.reason = Some(reasons.join("; "));
    }
    state
}

/// The configured exclusions plus the cache dir and, when inside the workspace, the vault.
fn excluded_globs(
    settings: &KnowledgeGraphSettings,
    workspace_root: &Path,
    cache_dir: &Path,
    vault_root: Option<&Path>,
) -> Vec<String> {
    // Always exclude the cache dir itself so the lazy mtime check never compares
    // graph.json against the sibling files it just wrote.
    let mut excludes = settings.exclude.clone();
    excludes.extend(derive_cache_excludes(workspace_root, cache_dir));
    // v7: run artefacts live in the Obsidian vault, normally outside the
    // workspace — in which case the walker never sees them and this adds
    // nothing. It only matters when the vault sits *inside* the repo, where
    // indexing generated notes would poison the graph the same way `.aidp/**`
    // used to.
    if let Some(v) = vault_root {
        excludes.extend(derive_cache_excludes(workspace_root, v));
    }
    excludes
}

/// The snapshot of a graph taken from the cache as it is on disk.
fn reused_graph(
    cache_dir: &Path,
    status: KnowledgeGraphStatus,
    reason: Option<String>,
) -> KnowledgeGraphState {
    let graph_json = cache_dir.join(GRAPH_JSON_FILE);
    KnowledgeGraphState {
        graph_json: Some(graph_json.to_string_lossy().into_owned()),
        graph_report: opt_path(&cache_dir.join(GRAPH_REPORT_FILE)),
        graph_html: opt_path(&cache_dir.join(GRAPH_HTML_FILE)),
        cache_dir: Some(cache_dir.to_string_lossy().into_owned()),
        built_at: file_mtime_iso(&graph_json),
        ..KnowledgeGraphState::bare(status, reason)
    }
}

/// `refresh = never`: injects the committed graph when usable, skips otherwise.
fn never_refreshed(cache_dir: &Path) -> KnowledgeGraphState {
    let graph_json = cache_dir.join(GRAPH_JSON_FILE);
    let cache_present = graph_json.is_file();
    if cache_present && graph_is_usable(&graph_json) {
        reused_graph(
            cache_dir,
            KnowledgeGraphStatus::Skipped,
            Some("refresh=never: reusing existing cache without re-running graphify".into()),
        )
    } else if cache_present {
        // A committed but empty/corrupt graph must not be injected as if
        // usable — agents would be pointed at a dead graph (WI-P2-9).
        KnowledgeGraphState::skipped(
            "refresh=never: committed graph.json is empty or unparseable; skipping injection",
        )
    } else {
        KnowledgeGraphState::skipped("refresh=never and no cache on disk: nothing to inject")
    }
}

/// The reason for a missing graphify CLI; `place` says where it was looked for.
fn not_found_reason(place: &str) -> String {
    format!(
        "graphify CLI not found {place}. Install with `pip install graphifyy` \
         or set {GRAPHIFY_BIN_ENV} to an explicit path."
    )
}

/// Which graphify binary to spawn. `Ok(None)` = not found on PATH (the
/// non-blocking "missing" path); `Err` = refused setting.
fn graphify_program(setting: &str) -> Result<Option<PathBuf>, String> {
    // Explicit override from the user's own environment: taken as-is, like
    // AIDP_CLAUDE_BIN.
    if let Ok(v) = std::env::var(GRAPHIFY_BIN_ENV) {
        if !v.is_empty() {
            return Ok(Some(PathBuf::from(v)));
        }
    }
    validate_bare_program(setting)?;
    Ok(crate::program::resolve_program(setting))
}

/// A repo-supplied `graphify_bin` must be a bare program name, resolved via
/// PATH only — never a path that could point into the repo itself.
fn validate_bare_program(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':']) {
        return Err(format!(
            "settings.knowledge_graph.graphify_bin must be a bare program name (no path); got {name:?}. Set {GRAPHIFY_BIN_ENV} for an explicit path."
        ));
    }
    Ok(())
}

/// Anchor `cache_dir` under the workspace: an absolute path, or a relative one
/// whose lexical normalization escapes via `..`, is refused.
fn resolve_cache_dir(workspace_root: &Path, cache_dir: &str) -> Result<PathBuf, String> {
    use std::path::Component;
    let p = Path::new(cache_dir);
    let refuse = || {
        format!(
            "settings.knowledge_graph.cache_dir must be a relative path inside the workspace; got {cache_dir:?}"
        )
    };
    if p.is_absolute() || p.has_root() {
        return Err(refuse());
    }
    let mut depth: usize = 0;
    for c in p.components() {
        match c {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => depth = depth.checked_sub(1).ok_or_else(refuse)?,
            Component::RootDir | Component::Prefix(_) => return Err(refuse()),
        }
    }
    let joined = workspace_root.join(p);

    // LOC-27: the lexical `..` check above stops a literal `../..` in
    // `cache_dir`, but not a symlinked ancestor (e.g. a component of the
    // joined path that is itself a symlink pointing outside the workspace).
    // Walk up to the deepest ancestor that actually exists on disk,
    // canonicalize it and the workspace root, and require the former to stay
    // under the latter before any directory gets created under it.
    let mut probe: &Path = &joined;
    let existing_ancestor = loop {
        if probe.exists() {
            break Some(probe.to_path_buf());
        }
        match probe.parent() {
            Some(parent) => probe = parent,
            None => break None,
        }
    };
    if let Some(ancestor) = existing_ancestor {
        let canon_ancestor = ancestor.canonicalize().map_err(|e| {
            format!("settings.knowledge_graph.cache_dir: failed to resolve {ancestor:?}: {e}")
        })?;
        let canon_ws = workspace_root.canonicalize().map_err(|e| {
            format!("settings.knowledge_graph.cache_dir: failed to resolve workspace root {workspace_root:?}: {e}")
        })?;
        if !canon_ancestor.starts_with(&canon_ws) {
            return Err(refuse());
        }
    }
    Ok(joined)
}

/// Glob patterns covering the cache directory (relative to the workspace) so
/// the freshness walk does not count files we just produced.
fn derive_cache_excludes(workspace_root: &Path, cache_dir: &Path) -> Vec<String> {
    let ws = workspace_root
        .canonicalize()
        .unwrap_or_else(|_| workspace_root.to_path_buf());
    let cache_abs = cache_dir
        .canonicalize()
        .unwrap_or_else(|_| cache_dir.to_path_buf());
    let Ok(rel) = cache_abs.strip_prefix(&ws) else {
        return Vec::new(); // cache lives outside the workspace; the walker won't see it
    };
    let rel_str = to_forward_slashes(&rel.to_string_lossy());
    if rel_str.is_empty() {
        return Vec::new();
    }
    vec![format!("{rel_str}/"), format!("{rel_str}/**")]
}

/// Known non-code / documentation / data / asset extensions. Under `code_only`
/// (the v7 default), graphify indexes only code, so a change to one of these
/// files can never be reflected in the graph and must NOT invalidate the cache.
/// The list is intentionally a DENYLIST of well-known non-code types: anything
/// not listed (including unknown extensions and extension-less files) still
/// invalidates, so we can never reuse a graph that might be stale.
const NON_CODE_EXTS: &[&str] = &[
    "md", "markdown", "txt", "rst", "adoc", "json", "yaml", "yml", "toml", "ini", "cfg", "conf",
    "csv", "tsv", "xml", "html", "htm", "css", "scss", "sass", "less", "lock", "log", "svg", "png",
    "jpg", "jpeg", "gif", "ico", "webp", "bmp", "pdf", "zip", "gz", "tgz", "tar", "7z", "woff",
    "woff2", "ttf", "otf", "eot", "mp4", "mov", "mp3", "wav", "map",
];

/// Under `code_only`, true when this file's extension is a known non-code type
/// (so it must not invalidate a code-only graph). Files with no extension or an
/// unknown extension return false → they still invalidate (conservative).
fn noncode_under_code_only(path: &Path, code_only: bool) -> bool {
    if !code_only {
        return false;
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => NON_CODE_EXTS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// Whether `graph.json` is newer than every tracked file under `--include`.
///
/// Walks the workspace with `walkdir`, pruning excluded directories at the
/// boundary (so we never recurse into `node_modules/`, `target/`, `.aidp/`,
/// the cache dir, ...), and short-circuits on the first file newer than
/// `graph.json`. Relies on OS mtime, not git. Under `code_only`, edits to
/// known non-code files (docs/data/assets) are ignored — graphify would never
/// reflect them, so they should not force a rebuild.
fn cache_is_fresh(
    graph_json: &Path,
    workspace_root: &Path,
    includes: &[String],
    excludes: &[String],
    code_only: bool,
) -> bool {
    let Ok(graph_meta) = std::fs::metadata(graph_json) else {
        return false;
    };
    let Ok(graph_mtime) = graph_meta.modified() else {
        return false;
    };
    let ws_root = workspace_root
        .canonicalize()
        .unwrap_or_else(|_| workspace_root.to_path_buf());

    let exclude_globs = compile_globs(excludes);
    let include_globs = compile_globs(includes);

    let walker = walkdir::WalkDir::new(&ws_root)
        .into_iter()
        .filter_entry(|e| {
            let Ok(rel) = e.path().strip_prefix(&ws_root) else {
                return true;
            };
            if rel.as_os_str().is_empty() {
                return true; // the root itself
            }
            let rel_str = to_forward_slashes(&rel.to_string_lossy());
            let is_dir = e.file_type().is_dir();
            !path_is_excluded(&rel_str, is_dir, excludes, &exclude_globs)
        });

    for entry in walker.flatten() {
        if entry.file_type().is_dir() {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(&ws_root) else {
            continue;
        };
        let rel_str = to_forward_slashes(&rel.to_string_lossy());
        if !includes.is_empty() && !matches_any(&rel_str, &include_globs) {
            continue;
        }
        // Under code_only, a non-code file (doc/data/asset) can't be in the
        // graph, so its mtime must not invalidate the cache.
        if noncode_under_code_only(entry.path(), code_only) {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(mtime) = meta.modified() {
                if mtime > graph_mtime {
                    return false;
                }
            }
        }
    }

    true
}

/// True when `rel` (a forward-slash relative path) is covered by any exclude.
///
/// Handles the common `base/**` form with a robust prefix check (so a `target`
/// directory is pruned by `target/**`), and falls back to `glob::Pattern` for
/// everything else — matching v4's scope-check conventions in `scope.rs`.
fn path_is_excluded(
    rel: &str,
    is_dir: bool,
    patterns: &[String],
    compiled: &[Option<glob::Pattern>],
) -> bool {
    for (p, compiled_pattern) in patterns.iter().zip(compiled) {
        if let Some(base) = p.strip_suffix("/**") {
            if rel == base || rel.starts_with(&format!("{base}/")) {
                return true;
            }
        }
        if let Some(pat) = compiled_pattern {
            if pat.matches(rel) {
                return true;
            }
            if is_dir && pat.matches(&format!("{rel}/")) {
                return true;
            }
        }
    }
    false
}

/// Compiles each pattern once; an invalid pattern becomes `None` and never matches.
fn compile_globs(patterns: &[String]) -> Vec<Option<glob::Pattern>> {
    crate::globs::compile_globs(patterns)
        .into_iter()
        .map(Result::ok)
        .collect()
}

/// One message per include or exclude pattern that will never match.
fn invalid_globs(includes: &[String], excludes: &[String]) -> Vec<String> {
    [includes, excludes]
        .into_iter()
        .flat_map(crate::globs::compile_globs)
        .filter_map(Result::err)
        .map(|invalid| format!("invalid knowledge_graph glob {invalid}"))
        .collect()
}

fn matches_any(rel: &str, compiled: &[Option<glob::Pattern>]) -> bool {
    compiled.iter().flatten().any(|pat| pat.matches(rel))
}

fn opt_path(p: &Path) -> Option<String> {
    if p.is_file() {
        Some(p.to_string_lossy().into_owned())
    } else {
        None
    }
}

fn file_mtime_iso(p: &Path) -> Option<String> {
    let meta = std::fs::metadata(p).ok()?;
    let mtime = meta.modified().ok()?;
    let dt: DateTime<Utc> = mtime.into();
    Some(aidp_util::time::iso_millis(dt))
}

fn now_iso(clock: &dyn Clock) -> String {
    aidp_util::time::iso_millis(clock.now_utc())
}

#[expect(clippy::too_many_arguments, reason = "a test shortens the limit")]
fn run_graphify(
    bin: &Option<PathBuf>,
    workspace_root: &Path,
    cache_dir: &Path,
    code_only: bool,
    excludes: &[String],
    clock: &dyn Clock,
    runner: &dyn ProcessRunner,
    limit: Duration,
) -> KnowledgeGraphState {
    let Some(bin) = bin else {
        return KnowledgeGraphState::failed_with_kind(
            not_found_reason("on PATH"),
            KgFailureKind::BinaryMissing,
        );
    };
    let bin = bin.display();
    let mut spec = ProcessSpec::new(bin.to_string())
        .arg(workspace_root.display().to_string())
        .arg(OUTPUT_FLAG)
        .arg(cache_dir.display().to_string());
    if code_only {
        spec = spec.arg(CODE_ONLY_FLAG);
    }
    for e in excludes {
        spec = spec.arg(EXCLUDE_FLAG).arg(e);
    }
    spec.piped_stdin = true;
    spec.piped_stdout = true;
    spec.piped_stderr = true;
    spec.owned_process_group = true;
    spec.exact_program = true;

    let run = runner.spawn(&spec).and_then(|mut child| {
        drop(child.take_stdin());
        finish_within(&mut *child, limit)
    });
    let output = match run {
        Ok(o) => o,
        Err(e) => {
            // NotFound is the common "graphifyy not installed" case; any other
            // I/O error is reported but still non-blocking.
            let reason = match e.kind() {
                std::io::ErrorKind::NotFound => not_found_reason(&format!("({bin})")),
                _ => format!("failed to spawn {bin}: {e}"),
            };
            let kind = match e.kind() {
                std::io::ErrorKind::NotFound => KgFailureKind::BinaryMissing,
                _ => KgFailureKind::Other,
            };
            return KnowledgeGraphState::failed_with_kind(reason, kind);
        }
    };

    let Some(code) = output.code else {
        return KnowledgeGraphState::failed_with_kind(
            format!(
                "graphify stopped after {} s without finishing",
                limit.as_secs()
            ),
            KgFailureKind::TimedOut,
        );
    };
    if code != 0 {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr_trim = stderr.trim();
        let reason = if stderr_trim.is_empty() {
            format!("graphify exited with status {code}")
        } else {
            format!(
                "graphify exited with status {code}: {}",
                truncate(stderr_trim, 400)
            )
        };
        return KnowledgeGraphState::failed(reason);
    }

    // Trust the on-disk artefacts, not stdout (graphify's CLI surface evolves).
    let graph_json = cache_dir.join(GRAPH_JSON_FILE);
    if !graph_json.is_file() {
        return KnowledgeGraphState::failed(format!(
            "graphify completed but produced no graph.json at {}",
            graph_json.display()
        ));
    }

    let graph_report = cache_dir.join(GRAPH_REPORT_FILE);
    let graph_html = cache_dir.join(GRAPH_HTML_FILE);
    let (files_indexed, communities) = parse_graph_metrics(&graph_json);

    KnowledgeGraphState {
        graph_json: Some(graph_json.to_string_lossy().into_owned()),
        graph_report: opt_path(&graph_report),
        graph_html: opt_path(&graph_html),
        cache_dir: Some(cache_dir.to_string_lossy().into_owned()),
        built_at: Some(now_iso(clock)),
        files_indexed,
        communities,
        status: KnowledgeGraphStatus::Fresh,
        reason: None,
        failure_kind: None,
    }
}

/// Best-effort extraction of node/community counts from a `graph.json`.
/// Graphify's exact key names may evolve; try obvious candidates, else skip.
/// A graph is usable for injection only if it parses and has at least one
/// recognized node. Empty (`{}`, `{"nodes":[]}`), unparseable, or unreadable
/// graphs return false → not injected/reused (WI-P2-9).
fn graph_is_usable(graph_json: &Path) -> bool {
    matches!(parse_graph_metrics(graph_json).0, Some(n) if n > 0)
}

fn parse_graph_metrics(graph_json: &Path) -> (Option<u64>, Option<u64>) {
    let Ok(bytes) = std::fs::read(graph_json) else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return (None, None);
    };

    let files_indexed =
        read_count(&v, &["files_indexed", "files", "node_count", "nodes"]).or_else(|| {
            v.get("nodes")
                .and_then(|n| n.as_array())
                .map(|a| a.len() as u64)
        });
    let communities = read_count(&v, &["communities_count", "communities", "n_communities"])
        .or_else(|| {
            v.get("communities")
                .and_then(|c| c.as_array())
                .map(|a| a.len() as u64)
        });

    (files_indexed, communities)
}

fn read_count(v: &serde_json::Value, keys: &[&str]) -> Option<u64> {
    for k in keys {
        if let Some(n) = v.get(*k).and_then(|n| n.as_u64()) {
            return Some(n);
        }
    }
    None
}

fn truncate(s: &str, max: usize) -> String {
    aidp_util::text::ellipsize(s, max, "...")
}

#[cfg(test)]
#[path = "../tests/unit/kg_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/kg_failure_kind_tests.rs"]
mod kg_failure_kind_tests;
