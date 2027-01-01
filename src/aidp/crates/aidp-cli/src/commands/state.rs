use crate::args::common::StateDirArgs;
use crate::args::state::StateOp;
use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use crate::state_db::existing_state_db;

const VAULT_REQUIRED: &str = "pass --vault <path> (the vault's new location)";

pub fn run(ctx: &Ctx, op: StateOp) -> anyhow::Result<CommandOutput> {
    match op {
        StateOp::Rebind {
            state: StateDirArgs { state_dir, force },
        } => rebind(ctx, state_dir, force),
        StateOp::Import {
            retry,
            state: StateDirArgs { state_dir, force },
        } => import(ctx, retry, state_dir, force),
        StateOp::Vacuum {
            state: StateDirArgs { state_dir, force },
        } => vacuum(state_dir, force),
    }
}

/// What `aidp state import` found and did.
#[derive(serde::Serialize)]
struct ImportOutcome {
    given_up: Vec<aidp_state::import_state::ImportFailed>,
    cleared: usize,
    issues: Vec<aidp_gateway::models::LegacyArchiveIssue>,
}

fn import(
    ctx: &Ctx,
    retry: bool,
    state_dir: Option<std::path::PathBuf>,
    force: bool,
) -> anyhow::Result<CommandOutput> {
    let (state_dir, file) = existing_state_db(state_dir)?;
    let database = aidp_state::db::StateDb::shared(&file)?;
    let given_up = aidp_state::import_state::failures(&database)?;
    let mut outcome = ImportOutcome {
        given_up,
        cleared: 0,
        issues: Vec::new(),
    };
    if retry {
        let _daemon_free =
            aidp_gateway::daemon_lock::DaemonLock::exclusive_with(&state_dir, force)?;
        outcome.cleared = aidp_state::import_state::clear_failures(&database)?;
        if let Some(vault) = ctx.vault_override() {
            let (_, issues) =
                aidp_gateway::legacy_archive::ensure_imported(&vault.root, &state_dir, false)?;
            outcome.issues = issues;
        }
    }
    Ok(CommandOutput::text(serde_json::to_string_pretty(&outcome)?))
}

fn rebind(
    ctx: &Ctx,
    state_dir: Option<std::path::PathBuf>,
    force: bool,
) -> anyhow::Result<CommandOutput> {
    let vault = ctx
        .vault_override()
        .ok_or_else(|| anyhow::anyhow!(VAULT_REQUIRED))?;
    let (state_dir, file) = existing_state_db(state_dir)?;
    let _daemon_free = aidp_gateway::daemon_lock::DaemonLock::exclusive_with(&state_dir, force)?;
    let database = aidp_state::db::StateDb::shared(&file)?;
    let report = aidp_gateway::state_rebind::rebind(&database, &vault.root)?;
    Ok(CommandOutput::text(serde_json::to_string_pretty(&report)?))
}

/// What `aidp state vacuum` did to the database file.
#[derive(serde::Serialize)]
struct VacuumOutcome {
    bytes_before: u64,
    bytes_after: u64,
}

fn vacuum(state_dir: Option<std::path::PathBuf>, force: bool) -> anyhow::Result<CommandOutput> {
    let (state_dir, file) = existing_state_db(state_dir)?;
    let _daemon_free = aidp_gateway::daemon_lock::DaemonLock::exclusive_with(&state_dir, force)?;
    let database = aidp_state::db::StateDb::shared(&file)?;
    let bytes_before = std::fs::metadata(&file)?.len();
    database.compact()?;
    let outcome = VacuumOutcome {
        bytes_before,
        bytes_after: std::fs::metadata(&file)?.len(),
    };
    Ok(CommandOutput::text(serde_json::to_string_pretty(&outcome)?))
}
