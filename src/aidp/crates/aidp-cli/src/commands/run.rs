use super::progress::{render_run_progress, render_run_view};
use super::run_loader::load_run;
use super::workflow::{clear_run_in_flight, emit_to_disk, in_flight_run_id, tally_task_statuses};
use crate::args::common::DaemonUrl;
use crate::args::run::RunOp;
use crate::args_io::{apply_key_value_inputs, parse_inputs_json, read_arg_or_stdin};
use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use crate::models::envelopes::RecordResumeEnvelope;
use crate::models::exec_request::ExecRequest;
use crate::models::exec_summary::ExecSummary;
use crate::models::run_start_envelope::RunStartEnvelope;
use crate::models::vault_location::VaultLocation;
use crate::output::to_spaced_json;
use crate::pipelines::resolve_pipeline_ref;
use aidp_core::models::constants::run_inputs::{INPUT_JIRA_KEY, INPUT_TARGET};
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::no_usage::NoUsage;
use aidp_core::run::system_ports::SystemPorts;
use aidp_gateway::models::gateway_http_error::GatewayHttpError;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_runs::native_runs::{NativeDeps, NativeRunManager};
use aidp_util::env::AUTO_APPROVE_GATES_ENV;
use std::path::{Path, PathBuf};

const FOREGROUND_TIMEOUT_SECS: u64 = 7 * 24 * 3600;
const EXECUTION_PLAN_FILE: &str = "execution-plan.json";
const UNKNOWN_WORKFLOW_STATUS: &str = "unknown";
const VAULT_LEAK_REMEDY: &str = "These paths belong under the configured vault, not the repo. Move them into the vault (or `git rm --cached` them if already committed) and re-run.";

pub fn run(ctx: &Ctx, op: RunOp) -> anyhow::Result<CommandOutput> {
    match op {
        RunOp::Init {
            pipeline,
            target,
            inputs,
        } => init(ctx, &pipeline, target, inputs),
        RunOp::Start {
            pipeline,
            target,
            inputs,
            input,
            approve_gate,
            inputs_file,
            stage_model,
        } => start(
            ctx,
            StartRequest {
                pipeline,
                target,
                inputs,
                input,
                approve_gate,
                inputs_file,
                stage_model,
            },
        ),
        RunOp::Exec {
            template,
            target,
            input,
            inputs_file,
            provider,
            approve_gate,
            foreground,
            url: DaemonUrl { url },
        } => exec(
            ctx,
            ExecRequest {
                template,
                target,
                input,
                inputs_file,
                provider,
                approve_gate,
                foreground,
                url,
            },
        ),
        RunOp::State { run } => render_run_progress(ctx, &run),
        RunOp::Show { run_id, json } => show(ctx, &run_id, json),
        RunOp::Summary { run } => summary(ctx, run),
        RunOp::Reconcile { run, from } => reconcile(ctx, &run, &from),
        RunOp::PlanExec { run } => plan_exec(ctx, &run),
        RunOp::RecordResume {
            run,
            workflow_run_id,
            approved_gate,
            pending_gate,
            crossed_boundary,
            from_result,
        } => record_resume(
            ctx,
            &run,
            ResumeRequest {
                workflow_run_id,
                approved_gate,
                pending_gate,
                crossed_boundary,
                from_result,
            },
        ),
        RunOp::StageTokens {
            session_id,
            agent_id,
            transcripts_dir,
        } => stage_tokens(ctx, &session_id, &agent_id, transcripts_dir),
        RunOp::Verify { run, stage } => verify(ctx, &run, stage),
    }
}

/// The `--inputs` object handed to `run init` and `run start`, empty when absent.
fn parse_inputs_flag(inputs: Option<String>) -> anyhow::Result<serde_json::Value> {
    let map = match inputs {
        Some(s) => parse_inputs_json(&s)?,
        None => serde_json::Map::new(),
    };
    Ok(serde_json::Value::Object(map))
}

/// Seeds `target` and `jira_key` from the positional target without overriding explicit inputs.
fn seed_target_inputs(inputs_json: &mut serde_json::Value, target: Option<String>) {
    let Some(target) = target else { return };
    if let serde_json::Value::Object(map) = inputs_json {
        let val = serde_json::Value::String(target);
        map.entry(INPUT_TARGET.to_string())
            .or_insert_with(|| val.clone());
        map.entry(INPUT_JIRA_KEY.to_string()).or_insert_with(|| val);
    }
}

fn init_run(
    ctx: &Ctx,
    pipeline: &Path,
    workspace: &Path,
    inputs: serde_json::Value,
    vault: Option<&aidp_core::models::vault::Vault>,
) -> anyhow::Result<aidp_core::models::run_state::RunState> {
    let system = SystemPorts::default();
    let ports = system.ports(ctx.git.as_ref(), &NoUsage, ctx.runner.as_ref());
    aidp_core::run::init_with(pipeline, workspace, inputs, vault, &ports)
}

fn init(
    ctx: &Ctx,
    pipeline: &str,
    target: Option<String>,
    inputs: Option<String>,
) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let pipeline = resolve_pipeline_ref(ctx, &workspace, pipeline)?;
    let mut inputs_json = parse_inputs_flag(inputs)?;
    seed_target_inputs(&mut inputs_json, target);
    let resolved = ctx.vault_override();
    let mut run_state = init_run(ctx, &pipeline, &workspace, inputs_json, resolved.as_ref())?;
    freeze_model_policy(&mut run_state, resolved.as_ref(), &[])?;
    let mut diagnostics = vec![format!("run_dir: {}", run_state.run_dir.display())];
    if let Some(resolved_vault) = &resolved {
        diagnostics.push(format!(
            "vault:   {} (via {})",
            resolved_vault.root.display(),
            resolved_vault.source.as_str()
        ));
        if let Some(a) = &resolved_vault.ambiguity {
            diagnostics.push(format!("warning: {a}"));
        }
    }
    Ok(CommandOutput::text(run_state.run_id.clone()).with_diagnostics(diagnostics))
}

struct StartRequest {
    pipeline: String,
    target: Option<String>,
    inputs: Option<String>,
    input: Vec<(String, String)>,
    approve_gate: Vec<String>,
    inputs_file: Option<PathBuf>,
    stage_model: Vec<String>,
}

/// Freezes the model policy of the vault and the `--stage-model` overrides into the run.
fn freeze_model_policy(
    run_state: &mut aidp_core::models::run_state::RunState,
    vault: Option<&aidp_core::models::vault::Vault>,
    stage_model: &[String],
) -> anyhow::Result<()> {
    let cli = aidp_core::model_policy::parse_cli_overrides(stage_model)
        .map_err(|message| anyhow::anyhow!(message))?;
    let config_file =
        vault.and_then(|resolved| aidp_tickets::state_access::config_file(&resolved.root).ok());
    let mut scratch = run_state.clone();
    aidp_core::model_policy::apply(&mut scratch, config_file.as_deref(), &cli);
    let overrides = scratch.model_overrides;
    aidp_core::run::update_state(run_state, |fresh| {
        fresh.model_overrides = overrides;
        Ok(())
    })
}

/// Builds the native launch request of `run exec`; [`exec`] sets its project.
/// The workspace and the vault are made absolute: the daemon does not share this current directory.
fn exec_launch(ctx: &Ctx, request: &ExecRequest) -> anyhow::Result<StartNativeRun> {
    let workspace = ctx.absolute(&ctx.workspace());
    resolve_pipeline_ref(ctx, &workspace, &request.template)?;
    let mut inputs_json = start_inputs(None, &request.inputs_file)?;
    let serde_json::Value::Object(map) = &mut inputs_json else {
        anyhow::bail!("--inputs-file must hold a JSON object");
    };
    apply_key_value_inputs(map, &request.input);
    Ok(StartNativeRun {
        client_request_id: None,
        template_id: request.template.clone(),
        inputs: map.clone().into_iter().collect(),
        target: request.target.clone(),
        workspace: Some(workspace),
        provider: request.provider.clone(),
        autonomous: false,
        auto_approve_gates: requested_gates(request.approve_gate.clone()),
        vault: ctx.vault_flag().map(|vault| ctx.absolute(vault)),
        no_vault: ctx.globals.no_vault,
        ..StartNativeRun::default()
    })
}

/// The exit status of a refused `run exec`: any other daemon failure is upstream.
fn start_failure(error: anyhow::Error) -> anyhow::Error {
    let message = error.to_string();
    let refusal = error
        .downcast_ref::<GatewayHttpError>()
        .map(|refusal| ApiStatus::from_status(refusal.status));
    let status = match refusal {
        Some(ApiStatus::Unauthorized | ApiStatus::Forbidden) => ExitStatus::PolicyRefusal,
        Some(ApiStatus::NotFound) => ExitStatus::NotFound,
        Some(ApiStatus::BadRequest) => ExitStatus::Usage,
        _ => ExitStatus::UpstreamFailure,
    };
    aidp_core::TypedExit { status, message }.into()
}

/// `aidp run exec`: starts a native run through the daemon, or drives it in-process.
fn exec(ctx: &Ctx, request: ExecRequest) -> anyhow::Result<CommandOutput> {
    let mut launch = exec_launch(ctx, &request)?;
    let workspace = launch
        .workspace
        .as_ref()
        .map(|workspace| workspace.display().to_string())
        .unwrap_or_default();
    if request.foreground {
        launch.project_id = aidp_gateway_sessions::projects::Projects::load(
            &aidp_gateway_base::paths::state_dir()?,
        )
        .add(&workspace)
        .id;
        return exec_foreground(launch);
    }
    let started =
        aidp_gateway::client::register_project(&request.url, workspace).and_then(|project| {
            launch.project_id = project.id;
            let body = serde_json::to_value(&launch)?;
            aidp_gateway::client::start_native_run(&request.url, body)
        });
    let answer = started.map_err(start_failure)?;
    Ok(CommandOutput::text(serde_json::to_string(&answer)?))
}

/// Runs the native executor in this process until the run settles; exit 0 only when it is done.
fn exec_foreground(launch: StartNativeRun) -> anyhow::Result<CommandOutput> {
    let state_dir = aidp_gateway_base::paths::state_dir()?;
    let bus = std::sync::Arc::new(aidp_gateway_base::bus::Bus::new());
    let projects = std::sync::Arc::new(aidp_gateway_sessions::projects::Projects::load(&state_dir));
    let sessions = aidp_gateway_sessions::sessions::SessionManager::try_load(
        &state_dir,
        bus.clone(),
        projects.clone(),
    )?
    .with_mcp_catalog(std::sync::Arc::new(aidp_gateway::mcp_hub_catalog::usable));
    let deps = NativeDeps::new(
        sessions,
        projects,
        bus,
        std::sync::Arc::new(aidp_gateway_base::models::budget_guard::AlwaysAllow),
        std::sync::Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
        &state_dir,
        aidp_core::skills::skill_root(),
    );
    let manager = NativeRunManager::new(deps);
    let run_id = manager.start(launch)?;
    let timeout = std::time::Duration::from_secs(FOREGROUND_TIMEOUT_SECS);
    let view = manager
        .wait_for(&run_id, timeout)
        .ok_or_else(|| anyhow::anyhow!("run {run_id} vanished"))?;
    let summary = ExecSummary {
        run_id,
        status: view.status,
        reason: view.reason,
    };
    let status = if view.status == RunStatus::Done {
        ExitStatus::Success
    } else {
        ExitStatus::NegativeVerdict
    };
    Ok(CommandOutput::text(serde_json::to_string(&summary)?).with_exit(status))
}

/// The inputs JSON of `run start`: `--inputs-file`, else `--inputs`, else empty.
fn start_inputs(
    inputs: Option<String>,
    inputs_file: &Option<PathBuf>,
) -> anyhow::Result<serde_json::Value> {
    match (inputs, inputs_file) {
        (_, Some(p)) => {
            let s = std::fs::read_to_string(p)
                .map_err(|e| anyhow::anyhow!("--inputs-file {}: {e}", p.display()))?;
            serde_json::from_str(&s)
                .map_err(|e| anyhow::anyhow!("--inputs-file {} invalid JSON: {e}", p.display()))
        }
        (inputs, None) => parse_inputs_flag(inputs),
    }
}

/// Gates to pre-approve: the flag when given, else the comma-separated environment variable.
fn requested_gates(approve_gate: Vec<String>) -> Vec<String> {
    if !approve_gate.is_empty() {
        return approve_gate;
    }
    std::env::var(AUTO_APPROVE_GATES_ENV)
        .ok()
        .map(|raw| aidp_core::run::parse_auto_approve_gates(&raw))
        .unwrap_or_default()
}

/// Bakes the requested gate approvals into the run before its first emit.
/// Returns the approved gates; unknown names become warnings in `diagnostics`.
fn pre_approve_gates(
    run_state: &mut aidp_core::models::run_state::RunState,
    requested: &[String],
    diagnostics: &mut Vec<String>,
) -> anyhow::Result<Vec<String>> {
    if requested.is_empty() {
        return Ok(Vec::new());
    }
    let pipe = aidp_core::pipeline::load(&run_state.pipeline_path)?;
    let (to_approve, unknown) = aidp_core::run::resolve_approve_gates(&pipe, requested);
    for u in &unknown {
        diagnostics.push(format!(
            "warning: --approve-gate {u}: no stage declares a gate by that name in this pipeline; ignored"
        ));
    }
    if !to_approve.is_empty() {
        aidp_core::run::record_resume(run_state, None, &to_approve, None, None)?;
    }
    Ok(to_approve)
}

fn start(ctx: &Ctx, request: StartRequest) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let pipeline_path = resolve_pipeline_ref(ctx, &workspace, &request.pipeline)?;
    let mut inputs_json = start_inputs(request.inputs, &request.inputs_file)?;
    if let serde_json::Value::Object(map) = &mut inputs_json {
        apply_key_value_inputs(map, &request.input);
    }
    seed_target_inputs(&mut inputs_json, request.target);
    let resolved = ctx.vault_override();
    let mut run_state = init_run(
        ctx,
        &pipeline_path,
        &workspace,
        inputs_json,
        resolved.as_ref(),
    )?;
    freeze_model_policy(&mut run_state, resolved.as_ref(), &request.stage_model)?;
    let requested = requested_gates(request.approve_gate);
    let mut diagnostics = Vec::new();
    let auto_approved = match pre_approve_gates(&mut run_state, &requested, &mut diagnostics) {
        Ok(approved) => approved,
        Err(e) => {
            return Ok(CommandOutput::empty()
                .with_diagnostics(diagnostics)
                .with_failure(e))
        }
    };
    let (script_path, emitted) = match emit_to_disk(ctx, &workspace, &mut run_state, None) {
        Ok(emitted) => emitted,
        Err(e) => {
            return Ok(CommandOutput::empty()
                .with_diagnostics(diagnostics)
                .with_failure(e))
        }
    };
    let already: std::collections::HashSet<String> = aidp_core::run::approved_gates(&run_state)
        .into_iter()
        .collect();
    let remaining: Vec<String> = emitted
        .gates
        .iter()
        .filter(|g| !already.contains(g.as_str()))
        .cloned()
        .collect();
    let envelope = RunStartEnvelope {
        auto_approved_gates: &auto_approved,
        awaiting_composite: emitted.awaiting_composite.is_some(),
        awaiting_plan: emitted.awaiting_plan.is_some(),
        gates: &remaining,
        last_workflow_status: &run_state.last_workflow_status,
        run_dir: run_state.run_dir.display().to_string(),
        run_id: &run_state.run_id,
        script_path: script_path.display().to_string(),
        vault: resolved.as_ref().map(|resolved_vault| VaultLocation {
            root: resolved_vault.root.display().to_string(),
            source: resolved_vault.source.as_str(),
        }),
        warnings: run_state
            .init_warnings
            .iter()
            .chain(emitted.warnings.iter())
            .cloned()
            .collect(),
    };
    Ok(CommandOutput::text(serde_json::to_string(&envelope)?).with_diagnostics(diagnostics))
}

/// `aidp run show <run_id> [--json]`: the stored run state, read from the state database.
fn show(ctx: &Ctx, run_id: &str, json: bool) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let run_state = load_run(ctx, &workspace, run_id)?;
    if json {
        return Ok(CommandOutput::text(serde_json::to_string_pretty(
            &run_state,
        )?));
    }
    let mut text = aidp_core::run::render_summary(&run_state);
    if let Some(line) = plan_task_status_line(&run_state) {
        text.push('\n');
        text.push_str(&line);
    }
    Ok(CommandOutput::text(text))
}

fn summary(ctx: &Ctx, run: Option<String>) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let Some(run) = run.or_else(|| in_flight_run_id(&workspace)) else {
        return Ok(CommandOutput::empty());
    };
    let run_state = load_run(ctx, &workspace, &run)?;
    let mut text = aidp_core::run::render_summary(&run_state);
    if let Some(line) = plan_task_status_line(&run_state) {
        text.push('\n');
        text.push_str(&line);
    }
    Ok(render_run_view(ctx.format(), &run_state, text))
}

/// `- plan tasks by status: cancelled: 1, done: 3`, or `None` when no plan task exists.
/// `cancelled` counts apart from `failed`: a never-dispatched task did not error.
fn plan_task_status_line(run_state: &aidp_core::models::run_state::RunState) -> Option<String> {
    if run_state.plan_schedules.is_empty() {
        return None;
    }
    let counts = tally_task_statuses(
        run_state
            .plan_schedules
            .values()
            .flat_map(|s| s.tasks.iter()),
    );
    if counts.is_empty() {
        return None;
    }
    let parts: Vec<String> = counts
        .iter()
        .map(|(key, count)| format!("{key}: {count}"))
        .collect();
    Some(format!("- plan tasks by status: {}", parts.join(", ")))
}

/// The Workflow result JSON, from a file or from stdin when `from` is `-`.
fn read_result_source(from: &str) -> anyhow::Result<serde_json::Value> {
    let text = read_arg_or_stdin(from)?;
    serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("parse {from}: {e}"))
}

/// The stderr lines reporting vault artefacts written into the repo tree.
pub fn vault_leak_lines(leaks: &[aidp_core::vault_leak::VaultLeak]) -> Vec<String> {
    let mut lines = vec![format!(
        "error: {} vault artefact(s) were written into the repo tree instead of the vault:",
        leaks.len()
    )];
    for leak in leaks {
        lines.push(format!(
            "  {} ({:?}): {}",
            leak.path, leak.kind, leak.reason
        ));
    }
    lines.push(VAULT_LEAK_REMEDY.to_string());
    lines
}

/// Compiles the run's typed execution plan and writes it pretty-printed into the run dir.
fn plan_exec(ctx: &Ctx, run: &str) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let run_state = load_run(ctx, &workspace, run)?;
    let pipe = aidp_core::pipeline::load(&run_state.pipeline_path)?;
    let plan = aidp_core::exec_plan::compile_exec_plan(
        &pipe,
        &run_state,
        &aidp_core::models::workflow_emit::DiskPlanSource,
    )?;
    let path = run_state.run_dir.join(EXECUTION_PLAN_FILE);
    std::fs::write(&path, serde_json::to_vec_pretty(&plan)?)
        .map_err(|e| anyhow::anyhow!("write {}: {e}", path.display()))?;
    let absolute = aidp_util::paths::plain_path(&std::fs::canonicalize(&path)?);
    Ok(CommandOutput::text(absolute.display().to_string()))
}

fn reconcile(ctx: &Ctx, run: &str, from: &str) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.workspace();
    let mut run_state = load_run(ctx, &workspace, run)?;
    let result = read_result_source(from)?;
    let usage = aidp_gateway_sessions::builtin_providers::usage_reader(None);
    let system = SystemPorts::default();
    let ports = system.ports(ctx.git.as_ref(), usage.as_ref(), ctx.runner.as_ref());
    let anomalies = aidp_core::run::reconcile_with(&mut run_state, &result, &ports)?;
    aidp_gateway_sessions::pixellab_usage::record_run(&run_state);
    clear_run_in_flight(&workspace);
    let mut diagnostics: Vec<String> = anomalies.iter().map(|a| format!("warning: {a}")).collect();
    let output = render_run_view(
        ctx.format(),
        &run_state,
        aidp_core::run::render_summary(&run_state),
    );
    if !run_state.vault_leaks.is_empty() {
        diagnostics.extend(vault_leak_lines(&run_state.vault_leaks));
        return Ok(output
            .with_diagnostics(diagnostics)
            .with_exit(ExitStatus::PolicyRefusal));
    }
    Ok(output.with_diagnostics(diagnostics))
}

struct ResumeRequest {
    workflow_run_id: Option<String>,
    approved_gate: Vec<String>,
    pending_gate: Option<String>,
    crossed_boundary: Option<String>,
    from_result: Option<PathBuf>,
}

/// Merge the anchor stored in a Workflow result file with the explicit flags, which win.
/// A file without a gate still yields its runId; a missing or malformed file is an error.
fn merge_result_anchor(
    path: &Path,
    workflow_run_id: Option<String>,
    pending_gate: Option<String>,
    diagnostics: &mut Vec<String>,
) -> anyhow::Result<(Option<String>, Option<String>)> {
    use anyhow::Context;
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let anchor = aidp_core::run::parse_resume_anchor(&raw)
        .with_context(|| format!("failed to parse {}", path.display()))?;
    if anchor.pending_gate.is_none() {
        diagnostics.push(format!(
            "warning: no gate recovered from {} (status: {})",
            path.display(),
            anchor
                .workflow_status
                .as_deref()
                .unwrap_or(UNKNOWN_WORKFLOW_STATUS)
        ));
    }
    Ok((
        workflow_run_id.or(anchor.workflow_run_id),
        pending_gate.or(anchor.pending_gate),
    ))
}

fn record_resume(ctx: &Ctx, run: &str, request: ResumeRequest) -> anyhow::Result<CommandOutput> {
    let mut run_state = load_run(ctx, &ctx.workspace(), run)?;
    let mut diagnostics = Vec::new();
    let (workflow_run_id, pending_gate) = match request.from_result {
        Some(path) => merge_result_anchor(
            &path,
            request.workflow_run_id,
            request.pending_gate,
            &mut diagnostics,
        )?,
        None => (request.workflow_run_id, request.pending_gate),
    };
    aidp_core::run::record_resume(
        &mut run_state,
        workflow_run_id,
        &request.approved_gate,
        pending_gate,
        request.crossed_boundary,
    )?;
    let envelope = RecordResumeEnvelope {
        ok: true,
        workflow_run_id: &run_state.workflow_run_id,
        approved_gates: aidp_core::run::approved_gates(&run_state),
        pending_gate: &run_state.pending_gate,
        crossed_boundaries: &run_state.crossed_boundaries,
    };
    Ok(CommandOutput::text(to_spaced_json(&envelope)?).with_diagnostics(diagnostics))
}

fn stage_tokens(
    ctx: &Ctx,
    session_id: &str,
    agent_id: &str,
    claude_projects_dir: Option<PathBuf>,
) -> anyhow::Result<CommandOutput> {
    let projects_dir = claude_projects_dir.or_else(|| super::cost::transcripts_dir(ctx));
    let usage = aidp_gateway_sessions::builtin_providers::usage_reader(projects_dir)
        .agent_tokens(session_id, agent_id)?;
    Ok(CommandOutput::text(serde_json::to_string_pretty(&usage)?))
}

fn verify(ctx: &Ctx, run: &str, stage: Option<String>) -> anyhow::Result<CommandOutput> {
    let run_state = load_run(ctx, &ctx.workspace(), run)?;
    let verdicts: Vec<_> = run_state
        .stages
        .iter()
        .filter(|s| stage.as_deref().map(|n| n == s.name).unwrap_or(true))
        .flat_map(aidp_core::verify::verify_outputs)
        .collect();
    Ok(CommandOutput::json(
        ctx.format(),
        serde_json::to_value(&verdicts)?,
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/run_tests.rs"]
mod run_tests;
