use super::CommandOutput;
use crate::args::VaultOp;
use crate::ctx::Ctx;
use aidp_util::names::OBSIDIAN_DIR;
use std::path::{Path, PathBuf};

const DEFAULT_VAULT_REMEDY: &str = "no vault resolved. Pass --vault <path>, set AIDP_VAULT, or create an Obsidian vault next to your repos (a directory containing .obsidian/).";

pub fn run(ctx: &Ctx, op: VaultOp) -> anyhow::Result<CommandOutput> {
    match op {
        VaultOp::Status => status(
            ctx,
            ctx.format(),
            ctx.workspace_root_flag().map(Path::to_path_buf),
            ctx.vault_flag().map(Path::to_path_buf),
        ),
        VaultOp::ArchiveLegacy {
            apply,
            dry_run: _,
            force,
            state_dir,
        } => archive_legacy(ctx, apply, force, state_dir),
        VaultOp::Init { no_config } => init(
            ctx,
            ctx.vault_flag().map(Path::to_path_buf),
            ctx.workspace_root_flag().map(Path::to_path_buf),
            no_config,
        ),
    }
}

/// Everything `aidp vault status` reports — also reused by `doctor`.
#[derive(serde::Serialize)]
pub struct VaultStatus {
    pub configured: bool,
    pub root: Option<String>,
    pub source: Option<&'static str>,
    pub exists: bool,
    pub is_obsidian_vault: bool,
    pub pipelines_dir: Option<String>,
    /// `<vault>/Knowledge/<repo>`, the durable per-project knowledge base.
    /// Reported next to the run layout so users see whether the project is documented.
    pub knowledge_dir: Option<String>,
    pub knowledge_topics: usize,
    pub repo_segment: String,
    pub repos: usize,
    pub runs: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambiguity: Option<String>,
    pub config_file: Option<String>,
    /// Legacy in-repo runs still readable from this workspace.
    pub legacy_runs: usize,
}

pub fn collect_vault_status(workspace_root: &Path, explicit: Option<&Path>) -> VaultStatus {
    let resolved_vault = aidp_core::vault::resolve(explicit, workspace_root);
    let (mut repos, mut runs) = (0usize, 0usize);
    if let Some(vault) = &resolved_vault {
        if let Ok(database) = aidp_core::run::database_for(Some(&vault.root), workspace_root) {
            repos = aidp_core::run::repos(&database).map_or(0, |found| found.len());
            runs = aidp_core::run::count(&database, None).map_or(0, |total| total as usize);
        }
    }
    let repo_seg = aidp_core::vault::repo_segment(workspace_root);
    let knowledge = resolved_vault
        .as_ref()
        .map(|vault| vault.knowledge_dir(&repo_seg));
    let knowledge_topics = knowledge
        .as_deref()
        .map(|d| read_child_dirs(d).len())
        .unwrap_or(0);
    let legacy_runs = aidp_core::run::database_for(None, workspace_root)
        .ok()
        .and_then(|database| {
            aidp_core::run::list_summaries(
                &database,
                &aidp_core::models::run_record::RunFilter {
                    workspace_root: Some(workspace_root.to_string_lossy().into_owned()),
                    ..Default::default()
                },
            )
            .ok()
        })
        .map_or(0, |found| {
            found
                .iter()
                .filter(|record| record.vault_root.is_none())
                .count()
        });

    VaultStatus {
        configured: resolved_vault.is_some(),
        root: resolved_vault
            .as_ref()
            .map(|vault| vault.root.display().to_string()),
        source: resolved_vault.as_ref().map(|vault| vault.source.as_str()),
        exists: resolved_vault
            .as_ref()
            .map(|vault| vault.root.is_dir())
            .unwrap_or(false),
        is_obsidian_vault: resolved_vault
            .as_ref()
            .map(|vault| vault.root.join(".obsidian").is_dir())
            .unwrap_or(false),
        pipelines_dir: resolved_vault
            .as_ref()
            .map(|vault| vault.pipelines_dir().display().to_string()),
        knowledge_dir: knowledge.as_ref().map(|d| d.display().to_string()),
        knowledge_topics,
        repo_segment: repo_seg,
        repos,
        runs,
        ambiguity: resolved_vault
            .as_ref()
            .and_then(|vault| vault.ambiguity.clone()),
        config_file: aidp_core::vault::config_file().map(|p| p.display().to_string()),
        legacy_runs,
    }
}

fn read_child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut paths: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|n| !n.starts_with('.'))
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    paths
}

fn status(
    ctx: &Ctx,
    format: Option<aidp_core::Format>,
    workspace_root: Option<PathBuf>,
    vault: Option<PathBuf>,
) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.cwd_or(workspace_root);
    let vault_status = collect_vault_status(&workspace, vault.as_deref());
    let value = serde_json::to_value(&vault_status)?;
    let rendered = crate::output::render_value(format.unwrap_or_default(), &value)?;
    Ok(CommandOutput::text(rendered))
}

/// Merges the vault path into `~/.aidp/config.json`, keeping every other key.
/// The file is shared with anything else that may live under `~/.aidp/`.
fn write_vault_config(vault_root: &Path) -> anyhow::Result<PathBuf> {
    let cfg = aidp_core::vault::config_file().ok_or_else(|| {
        anyhow::anyhow!("cannot locate the home directory for ~/.aidp/config.json")
    })?;
    write_vault_key(&cfg, vault_root)?;
    Ok(cfg)
}

/// Sets `vault` in the config file `cfg`; a file that is not a JSON object is refused and kept.
fn write_vault_key(cfg: &Path, vault_root: &Path) -> anyhow::Result<()> {
    let refused = |failure: aidp_gateway::models::enums::ProviderSettingsFailure| {
        let (_, body) = failure.into_reply();
        let reason = body["error"].as_str().unwrap_or_default();
        anyhow::anyhow!("{}: {reason}", cfg.display())
    };
    let _guard = aidp_gateway::provider_config_file::lock_updates();
    let mut doc = aidp_gateway::provider_config_file::load_document(cfg).map_err(refused)?;
    if let serde_json::Value::Object(m) = &mut doc {
        m.insert(
            "vault".into(),
            serde_json::Value::String(vault_root.display().to_string()),
        );
    }
    aidp_gateway::provider_config_file::write_document(cfg, &doc).map_err(refused)
}

fn init(
    ctx: &Ctx,
    vault: Option<PathBuf>,
    workspace_root: Option<PathBuf>,
    no_config: bool,
) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.cwd_or(workspace_root);
    let resolved = aidp_core::vault::resolve(vault.as_deref(), &workspace)
        .ok_or_else(|| anyhow::anyhow!(DEFAULT_VAULT_REMEDY))?;
    resolved.ensure_skeleton()?;
    let obsidian = resolved.root.join(OBSIDIAN_DIR);
    let created_vault_marker = !obsidian.exists();
    std::fs::create_dir_all(&obsidian)?;
    aidp_core::obsidian::ensure_knowledge_index(&resolved.root);

    let mut lines: Vec<String> = Vec::new();
    if !no_config {
        let cfg = write_vault_config(&resolved.root)?;
        lines.push(format!("config:  {}", cfg.display()));
    }
    lines.push(format!(
        "vault:   {} (via {})",
        resolved.root.display(),
        resolved.source.as_str()
    ));
    lines.push(format!("layout:  {}", resolved.pipelines_dir().display()));
    lines.push(format!(
        "knowledge: {}",
        resolved.knowledge_root().display()
    ));
    if created_vault_marker {
        lines.push(
            "note:    created .obsidian/ — open this folder in Obsidian to use it as a vault"
                .to_string(),
        );
    }
    Ok(CommandOutput::text(lines.join("\n")))
}

const BYTES_PER_KIB: f64 = 1024.0;
const BYTE_UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];

fn human_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= BYTES_PER_KIB && unit < BYTE_UNITS.len() - 1 {
        value /= BYTES_PER_KIB;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", BYTE_UNITS[0])
    } else {
        format!("{value:.1} {}", BYTE_UNITS[unit])
    }
}

fn archive_legacy(
    ctx: &Ctx,
    apply: bool,
    force: bool,
    state_dir: Option<PathBuf>,
) -> anyhow::Result<CommandOutput> {
    let vault = ctx
        .vault_override()
        .ok_or_else(|| anyhow::anyhow!(DEFAULT_VAULT_REMEDY))?;
    let state_dir = match state_dir {
        Some(dir) => dir,
        None => aidp_state::state_dir()?,
    };
    let options = aidp_gateway::models::LegacyArchiveOptions {
        vault_root: vault.root,
        state_dir,
        apply,
        force,
    };
    let report = aidp_gateway::legacy_archive::run(&options)?;
    let rendered = match ctx.format() {
        Some(aidp_core::Format::Text) => render_archive_text(&report, apply),
        format => crate::output::render_value(
            format.unwrap_or(aidp_core::Format::JsonPretty),
            &serde_json::to_value(&report)?,
        )?,
    };
    let output = CommandOutput::text(rendered);
    if !report.errors.is_empty() {
        return Ok(output
            .with_exit(aidp_core::ExitStatus::Internal)
            .with_failure(anyhow::anyhow!(
                "{} item(s) could not be moved",
                report.errors.len()
            )));
    }
    if apply && !force && !report.blocked.is_empty() {
        return Ok(output
            .with_exit(aidp_core::ExitStatus::PolicyRefusal)
            .with_diagnostics(vec![format!(
                "{} blocker(s) kept their category from being archived (see the report; --force archives it as is)",
                report.blocked.len()
            )]));
    }
    Ok(output)
}

fn render_issues(
    lines: &mut Vec<String>,
    title: &str,
    issues: &[aidp_gateway::models::LegacyArchiveIssue],
) {
    if issues.is_empty() {
        return;
    }
    lines.push(format!("{title} ({}):", issues.len()));
    let limit = aidp_gateway::models::constants::legacy_archive::TEXT_ISSUE_LIMIT;
    for issue in issues.iter().take(limit) {
        lines.push(format!(
            "  [{}] {}: {}",
            issue.category.as_str(),
            issue.path,
            issue.reason
        ));
    }
    if issues.len() > limit {
        lines.push(format!(
            "  ... {} more (use --format json for the full list)",
            issues.len() - limit
        ));
    }
}

fn render_archive_text(
    report: &aidp_gateway::models::LegacyArchiveReport,
    requested_apply: bool,
) -> String {
    let mut lines = vec![format!(
        "legacy archive of {} (state dir {}): {}",
        report.vault_root.display(),
        report.state_dir.display(),
        match (report.applied, requested_apply) {
            (true, _) => "applied",
            (false, true) => "applied, nothing moved",
            (false, false) => "dry run, nothing moved",
        }
    )];
    for total in &report.totals {
        lines.push(format!(
            "  {:<16} {} item(s), {} file(s), {}",
            total.category.as_str(),
            total.entries,
            total.files,
            human_size(total.size)
        ));
    }
    lines.push(format!(
        "  total: {} item(s), {}",
        report.entries.len(),
        human_size(report.total_size)
    ));
    render_issues(
        &mut lines,
        "blockers, category not archived unless --force",
        &report.blocked,
    );
    render_issues(
        &mut lines,
        "left in place, not provably legacy",
        &report.kept,
    );
    render_issues(
        &mut lines,
        "moved with their folder, in no importer's scope",
        &report.listed,
    );
    render_issues(&mut lines, "errors while moving", &report.errors);
    match (&report.archive_dir, report.applied) {
        (Some(dir), _) => lines.push(format!("archived into {}", dir.display())),
        (None, true) => {}
        (None, false) if report.entries.is_empty() => lines.push("nothing to archive".to_string()),
        (None, false) => lines.push(
            "re-run with --apply (daemon stopped) to move these into <state_dir>/legacy-archive/"
                .to_string(),
        ),
    }
    lines.join("\n")
}

#[cfg(test)]
#[path = "../../tests/unit/vault_archive_render_tests.rs"]
mod archive_render_tests;

#[cfg(test)]
#[path = "../../tests/unit/vault_config_tests.rs"]
mod config_tests;
