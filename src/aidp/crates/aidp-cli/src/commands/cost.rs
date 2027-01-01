use super::run_loader::load_run;
use crate::args::common::{DaemonUrl, StateDirArgs};
use crate::args::cost::CostOp;
use crate::ctx::{home_path, provider_layout, Ctx};
use crate::models::command_output::CommandOutput;
use crate::models::cost_model_row::CostModelRow;
use crate::models::cost_report::CostReport;
use crate::models::cost_stage_row::CostStageRow;
use crate::models::counterfactual_report::CounterfactualReport;
use crate::models::counterfactual_row::CounterfactualRow;
use crate::models::ledger_row::LedgerRow;
use crate::models::ledger_summary::LedgerSummary;
use crate::models::token_breakdown::TokenBreakdown;
use crate::state_db::existing_state_db;
use aidp_core::cost::anomaly::{is_anomaly, median_and_mad, modified_z_scores};
use aidp_core::cost::repricing::{
    reprice_usage, ALL_BASELINES_SELECTOR, BASELINE_LABEL_PREFIX, COUNTERFACTUAL_BASELINES,
};
use aidp_core::knowledge::{LEGACY_KNOWLEDGE_DIR, ROUTING_DECISIONS_FILE, ROUTING_DIR};
use aidp_core::models::constants::cost::ANOMALY_MIN_POINTS;
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_core::models::enums::{complexity_bucket::ComplexityBucket, usage_source::UsageSource};
use aidp_core::models::run_record::RunFilter;
use std::path::{Path, PathBuf};

const COST_LEDGER_PRICING_UNAVAILABLE: &str =
    "aidp cost ledger: pricing grid unavailable, cost_usd written as null";
const REPRICE_PRICING_UNAVAILABLE: &str = "cannot reprice the run";
const LEDGER_MAX_LINES: usize = 20_000;
const LEDGER_SCHEMA_VERSION: u32 = 1;
const NO_VAULT_REASON: &str = "no vault resolved";
const NO_COST_LEDGER_NOTE: &str =
    "no cost ledger attached to this run (unavailable) — nothing to replay";
const COST_ONLY_WARNING: &str =
    "contrefactuel de COÛT uniquement : il ne dit rien de la qualité qu'aurait eue l'autre modèle";

pub fn run(ctx: &Ctx, op: CostOp) -> anyhow::Result<CommandOutput> {
    match op {
        CostOp::Show { run } => show(ctx, &run),
        CostOp::Ticket {
            key,
            url: DaemonUrl { url },
        } => ticket(ctx, &key, &url),
        CostOp::Ledger { run, out } => ledger(ctx, &run, out),
        CostOp::Counterfactual { run, baseline } => counterfactual(ctx, &run, &baseline),
        CostOp::RecostSessions {
            apply,
            state: StateDirArgs { state_dir, force },
        } => recost_sessions(ctx, apply, state_dir, force),
        CostOp::Anomaly {
            repo,
            template,
            last,
        } => anomaly(ctx, &repo, template, last),
    }
}

/// `aidp cost recost-sessions`: old -> new stored cost per provider, written only with `--apply`.
fn recost_sessions(
    ctx: &Ctx,
    apply: bool,
    state_dir: Option<PathBuf>,
    force: bool,
) -> anyhow::Result<CommandOutput> {
    let (state_dir, file) = existing_state_db(state_dir)?;
    let _daemon_free = aidp_gateway::daemon_lock::DaemonLock::exclusive_with(&state_dir, force)?;
    let database = aidp_state::db::StateDb::shared(&file)?;
    let config = ctx.providers_config()?;
    let providers = aidp_gateway_sessions::builtin_providers::builtin_providers(
        aidp_gateway_sessions::builtin_providers::production_runner(),
        &config,
    );
    let changes =
        aidp_gateway_sessions::session_recost::recost_sessions(&database, &providers, apply)?;
    let mut per_provider: std::collections::BTreeMap<&str, (usize, f64, f64)> = Default::default();
    for change in &changes {
        let row = per_provider.entry(&change.provider).or_default();
        row.0 += 1;
        row.1 += change.old_usd.unwrap_or(0.0);
        row.2 += change.new_usd;
    }
    let mut lines: Vec<String> = per_provider
        .iter()
        .map(|(provider, (count, old, new))| {
            format!("{provider}: {count} sessions, {old:.4} -> {new:.4} USD")
        })
        .collect();
    lines.push(if apply {
        format!("applied: {} sessions rewritten", changes.len())
    } else {
        format!(
            "dry run: {} sessions would change (pass --apply)",
            changes.len()
        )
    });
    Ok(CommandOutput::text(lines.join("\n")))
}

/// Locate the provider's transcripts directory, honouring its environment override.
pub(super) fn transcripts_dir(ctx: &Ctx) -> Option<PathBuf> {
    let layout = provider_layout();
    if let Some(Ok(p)) = layout.transcripts_env.as_deref().map(std::env::var) {
        let pb = PathBuf::from(p);
        return pb.is_dir().then_some(pb);
    }
    let dir = home_path(ctx, layout.transcripts_dir)?;
    dir.is_dir().then_some(dir)
}

/// `aidp cost ticket <key>`: the daemon's cost report, or its footer line with `--format footer`.
fn ticket(ctx: &Ctx, key: &str, url: &Option<String>) -> anyhow::Result<CommandOutput> {
    let value = aidp_gateway::client::ticket_cost(url, key).map_err(crate::exit::daemon_failure)?;
    if ctx.footer() {
        let cost: aidp_gateway_sessions::ticket_cost::TicketCost = serde_json::from_value(value)?;
        return Ok(CommandOutput::text(
            aidp_gateway_sessions::ticket_cost::ticket_footer(&cost),
        ));
    }
    Ok(CommandOutput::json(ctx.format(), value))
}

fn show(ctx: &Ctx, run: &str) -> anyhow::Result<CommandOutput> {
    let format = ctx.format();
    let run_state = load_run(ctx, &ctx.workspace(), run)?;

    let mut stages = Vec::new();
    let mut total_usd = 0.0f64;
    let mut any_known = false;
    let mut all_unavailable = true;
    let mut any_budget = false;

    for stage in &run_state.stages {
        let row = match &stage.usage {
            Some(u) => {
                if u.source == UsageSource::Jsonl {
                    all_unavailable = false;
                }
                if u.source == UsageSource::Budget {
                    any_budget = true;
                }
                if let Some(c) = u.cost_usd {
                    total_usd += c;
                    any_known = true;
                }
                CostStageRow {
                    cost_usd: u.cost_usd,
                    model: u.model.clone(),
                    source: u.source.as_str(),
                    stage: stage.name.clone(),
                    tokens: Some(TokenBreakdown::from(u)),
                }
            }
            None => CostStageRow {
                cost_usd: None,
                model: None,
                source: UsageSource::Unavailable.as_str(),
                stage: stage.name.clone(),
                tokens: None,
            },
        };
        stages.push(row);
    }

    let by_model: Vec<CostModelRow> = run_state
        .cost
        .as_ref()
        .map(|c| {
            c.by_model
                .iter()
                .map(|(model, u)| CostModelRow {
                    cost_usd: u.cost_usd,
                    model: model.clone(),
                    tokens: TokenBreakdown::from(u),
                })
                .collect()
        })
        .unwrap_or_default();

    let total_source = if any_known && !all_unavailable {
        UsageSource::Jsonl
    } else if any_budget {
        UsageSource::Budget
    } else {
        UsageSource::Unavailable
    };

    let report = CostReport {
        by_model,
        pricing_version: run_state
            .cost
            .as_ref()
            .and_then(|c| c.pricing_version.clone()),
        run_id: run_state.run_id.clone(),
        stages,
        total_source: total_source.as_str(),
        total_usd: any_known.then_some(total_usd),
    };
    Ok(CommandOutput::json(format, serde_json::to_value(report)?))
}

/// Where the routing ledger goes: `--out` wins outright, else the durable per-repo
/// location under the vault, else the legacy in-repo knowledge directory.
fn ledger_destination(
    out: Option<PathBuf>,
    resolved: &Option<aidp_core::models::vault::Vault>,
    repo: &str,
    workspace: &Path,
) -> PathBuf {
    if let Some(o) = out {
        return o;
    }
    let knowledge_dir = match resolved {
        Some(vault) => vault.knowledge_dir(repo),
        None => workspace.join(LEGACY_KNOWLEDGE_DIR),
    };
    knowledge_dir.join(ROUTING_DIR).join(ROUTING_DECISIONS_FILE)
}

/// One ledger line per sub-agent. Every field is numeric or categorical: no prompt text.
fn ledger_row<'a>(
    run_state: &'a aidp_core::models::run_state::RunState,
    agent: &'a aidp_core::tokens::AgentUsage,
    repo: &'a str,
    prices: &'a aidp_core::cost::PriceTable,
) -> LedgerRow<'a> {
    let stage_state = run_state
        .stages
        .iter()
        .find(|s| Some(&s.name) == agent.stage.as_ref());
    let status = stage_state.map(|s| s.status);
    let loop_iters = agent
        .stage
        .as_ref()
        .and_then(|s| run_state.loops.get(s))
        .map(|l| l.iter);
    let gate = run_state
        .gates
        .iter()
        .find(|g| Some(&g.after_stage) == agent.stage.as_ref())
        .map(|g| g.decision.as_str().to_string());
    let tier = agent
        .model
        .as_deref()
        .map_or(aidp_core::models::constants::cost::UNKNOWN_TIER, |id| {
            prices.tier_key(id)
        });
    let cost_usd = prices
        .load_error()
        .is_none()
        .then(|| prices.cost_usd(tier, &agent.usage, None));
    LedgerRow {
        agent_id: &agent.agent_id,
        agent_type: agent.agent_type.as_deref(),
        bucket: ComplexityBucket::Medium.as_str(),
        cost_usd,
        gate,
        has_blocking_findings: None,
        loop_iters,
        model_pinned: agent.model.as_deref(),
        model_used: agent.model.as_deref(),
        pricing_version: prices.loaded_version(),
        repo,
        run_id: &run_state.run_id,
        schema_valid: true,
        stage: agent.stage.as_deref(),
        status,
        task_id: agent.task_id.as_deref(),
        template: &run_state.pipeline_id,
        tokens: TokenBreakdown::from(&agent.usage),
        tokens_source: UsageSource::Jsonl.as_str(),
        v: LEDGER_SCHEMA_VERSION,
    }
}

/// Appends one row per agent to the ledger, returning the number written.
fn append_ledger_rows(
    ctx: &Ctx,
    run_state: &aidp_core::models::run_state::RunState,
    workspace: &Path,
    dest: &Path,
    repo: &str,
    diagnostics: &mut Vec<String>,
    written: &mut u64,
) -> anyhow::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    rotate_ledger_if_needed(dest);
    let agents: Vec<aidp_core::tokens::AgentUsage> = match transcripts_dir(ctx) {
        Some(dir) => aidp_gateway_sessions::builtin_providers::usage_reader(Some(dir))
            .run_agents(workspace, &run_state.run_id, None)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let prices = aidp_core::cost::PriceTable::from_env_or_embedded();
    if let Some(reason) = prices.load_error() {
        diagnostics.push(format!("{COST_LEDGER_PRICING_UNAVAILABLE}: {reason}"));
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dest)?;
    let rows = agents
        .iter()
        .map(|agent| ledger_row(run_state, agent, repo, &prices));
    write_rows(&mut file, rows, written)
}

/// Writes one JSON line per row; `written` counts the lines written, also when a later one fails.
fn write_rows<R: serde::Serialize>(
    file: &mut impl std::io::Write,
    rows: impl Iterator<Item = R>,
    written: &mut u64,
) -> anyhow::Result<()> {
    for row in rows {
        writeln!(file, "{}", serde_json::to_string(&row)?)?;
        *written += 1;
    }
    Ok(())
}

fn ledger(ctx: &Ctx, run: &str, out: Option<PathBuf>) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let resolved = ctx.vault_override();
    let run_state = load_run(ctx, &workspace, run)?;
    let repo = run_state
        .repo
        .clone()
        .unwrap_or_else(|| aidp_core::vault::repo_segment(&workspace));
    let dest = ledger_destination(out, &resolved, &repo, &workspace);

    let mut diagnostics = Vec::new();
    let mut lines_written: u64 = 0;
    let mut write_error: Option<String> = None;
    if let Err(e) = append_ledger_rows(
        ctx,
        &run_state,
        &workspace,
        &dest,
        &repo,
        &mut diagnostics,
        &mut lines_written,
    ) {
        write_error = Some(e.to_string());
        diagnostics.push(format!("aidp cost ledger: write failed (swallowed): {e}"));
    }
    let summary = LedgerSummary {
        ledger_path: dest.display().to_string(),
        lines_written,
        write_error,
    };
    Ok(CommandOutput::text(serde_json::to_string_pretty(&summary)?).with_diagnostics(diagnostics))
}

/// Counts the `\n` bytes of `reader` through its fixed buffer.
fn count_newlines(mut reader: impl std::io::BufRead) -> usize {
    let mut count = 0;
    loop {
        let Ok(chunk) = reader.fill_buf() else {
            return count;
        };
        let len = chunk.len();
        if len == 0 {
            return count;
        }
        count += chunk.iter().filter(|byte| **byte == b'\n').count();
        reader.consume(len);
    }
}

/// Rotate the ledger at 20 000 lines by renaming it to `<name>.1` (clobbering
/// any previous `.1`).
fn rotate_ledger_if_needed(path: &Path) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    if count_newlines(std::io::BufReader::new(file)) < LEDGER_MAX_LINES {
        return;
    }
    let rotated = path.with_extension(match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{ext}.1"),
        None => "1".to_string(),
    });
    let _ = std::fs::rename(path, rotated);
}

fn counterfactual(ctx: &Ctx, run: &str, baseline: &str) -> anyhow::Result<CommandOutput> {
    let format = ctx.format();
    let run_state = load_run(ctx, &ctx.workspace(), run)?;

    let Some(by_model) = run_state.cost.as_ref().map(|c| &c.by_model) else {
        return Ok(CommandOutput::json(
            format,
            serde_json::json!({ "run_id": run, "note": NO_COST_LEDGER_NOTE }),
        ));
    };
    let actual_total: f64 = by_model.values().filter_map(|u| u.cost_usd).sum();
    let baselines: Vec<String> = if baseline == ALL_BASELINES_SELECTOR {
        COUNTERFACTUAL_BASELINES.iter().map(|b| b.label()).collect()
    } else {
        vec![baseline.to_string()]
    };
    let prices = aidp_core::cost::PriceTable::from_env_or_embedded();
    if let Some(reason) = prices.load_error() {
        anyhow::bail!("{REPRICE_PRICING_UNAVAILABLE}: {reason}");
    }
    let reprice_at = |tier: &str| -> f64 {
        let price = prices.price(tier);
        by_model.values().map(|u| reprice_usage(u, &price)).sum()
    };

    let mut results = Vec::new();
    for label in baselines {
        let counterfactual = reprice_at(label.trim_start_matches(BASELINE_LABEL_PREFIX));
        let savings = actual_total - counterfactual;
        let savings_pct = if actual_total > 0.0 {
            savings / actual_total * 100.0
        } else {
            0.0
        };
        let interpretation = if savings < 0.0 {
            format!("negative savings: {label} would have cost MORE than what was actually spent")
        } else {
            format!("{label} would have cost less by {savings_pct:.1}%")
        };
        results.push(CounterfactualRow {
            actual: actual_total,
            baseline: label,
            counterfactual,
            interpretation,
            savings,
            savings_pct,
        });
    }
    let report = CounterfactualReport {
        pricing_version_used: run_state
            .cost
            .as_ref()
            .and_then(|c| c.pricing_version.clone()),
        results,
        run_id: run,
        warning: COST_ONLY_WARNING,
    };
    Ok(CommandOutput::json(format, serde_json::to_value(report)?))
}

/// Outcome of `aidp cost anomaly`.
#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum AnomalyStatus {
    Ok,
    InsufficientData,
}

#[derive(serde::Serialize)]
struct AnomalyPoint {
    run_id: String,
    total_usd: f64,
}

/// The total cost of every run of `repo` that recorded one, oldest first, from the state database.
/// Run ids sort lexicographically because they start with a timestamp.
fn cost_points(
    vault_root: &Path,
    repo: &str,
    template: &Option<String>,
) -> anyhow::Result<Vec<AnomalyPoint>> {
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(vault_root)?;
    let filter = RunFilter {
        repo: Some(repo.to_string()),
        ..RunFilter::default()
    };
    let mut points: Vec<AnomalyPoint> = aidp_core::run::list_summaries(&database, &filter)?
        .into_iter()
        .filter(|run| template.as_ref().is_none_or(|t| &run.pipeline_id == t))
        .filter_map(|run| {
            Some(AnomalyPoint {
                total_usd: run.cost_usd?,
                run_id: run.run_id,
            })
        })
        .collect();
    points.sort_by(|a, b| a.run_id.cmp(&b.run_id));
    Ok(points)
}

fn anomaly(
    ctx: &Ctx,
    repo: &str,
    template: Option<String>,
    last: Option<usize>,
) -> anyhow::Result<CommandOutput> {
    let format = ctx.format();
    let Some(vault) = ctx.vault_override() else {
        return Ok(CommandOutput::json(
            format,
            serde_json::json!({ "status": AnomalyStatus::InsufficientData, "n": 0, "reason": NO_VAULT_REASON }),
        ));
    };
    let mut points = cost_points(&vault.root, repo, &template)?;
    if let Some(n) = last {
        if points.len() > n {
            points = points.split_off(points.len() - n);
        }
    }
    let n = points.len();
    if n < ANOMALY_MIN_POINTS {
        return Ok(CommandOutput::json(
            format,
            serde_json::json!({ "status": AnomalyStatus::InsufficientData, "n": n }),
        ));
    }
    Ok(anomaly_report(format, &points))
}

/// Flags each point by its modified z-score. A zero MAD flags nothing.
/// Exits with a negative verdict when any point is flagged.
fn anomaly_report(format: Option<aidp_core::Format>, points: &[AnomalyPoint]) -> CommandOutput {
    let values: Vec<f64> = points.iter().map(|p| p.total_usd).collect();
    let (median, mad) = median_and_mad(&values);
    let scores = modified_z_scores(&values);
    let mut any_flagged = false;
    let mut rows = Vec::new();
    for ((point, total), z) in points.iter().zip(values.iter()).zip(scores) {
        let flagged = mad != 0.0 && is_anomaly(z);
        any_flagged |= flagged;
        rows.push(serde_json::json!({
            "run_id": point.run_id,
            "total_usd": total,
            "modified_z": z,
            "flagged": flagged,
        }));
    }
    let output = CommandOutput::json(
        format,
        serde_json::json!({
            "status": AnomalyStatus::Ok,
            "n": points.len(),
            "median": median,
            "mad": mad,
            "points": rows,
            "any_flagged": any_flagged,
        }),
    );
    if any_flagged {
        return output.with_exit(ExitStatus::NegativeVerdict);
    }
    output
}

#[cfg(test)]
#[path = "../../tests/unit/cost_cmd_tests.rs"]
mod tests;
