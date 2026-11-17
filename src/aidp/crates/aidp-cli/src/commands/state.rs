use super::CommandOutput;
use crate::args::StateOp;
use crate::ctx::Ctx;

const VAULT_REQUIRED: &str = "pass --vault <path> (the vault's new location)";

pub fn run(ctx: &Ctx, op: StateOp) -> anyhow::Result<CommandOutput> {
    match op {
        StateOp::Rebind { state_dir, force } => rebind(ctx, state_dir, force),
        StateOp::Import {
            retry,
            state_dir,
            force,
        } => import(ctx, retry, state_dir, force),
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
    let state_dir = match state_dir {
        Some(dir) => dir,
        None => aidp_state::state_dir()?,
    };
    let file = aidp_state::db_path(&state_dir);
    anyhow::ensure!(
        file.is_file(),
        "no state database in {}: pass --state-dir (or set AIDP_GATEWAY_DIR)",
        state_dir.display()
    );
    let database = aidp_state::StateDb::shared(&file)?;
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
    let state_dir = match state_dir {
        Some(dir) => dir,
        None => aidp_state::state_dir()?,
    };
    let file = aidp_state::db_path(&state_dir);
    anyhow::ensure!(
        file.is_file(),
        "no state database in {}: pass --state-dir (or set AIDP_GATEWAY_DIR)",
        state_dir.display()
    );
    let _daemon_free = aidp_gateway::daemon_lock::DaemonLock::exclusive_with(&state_dir, force)?;
    let database = aidp_state::StateDb::shared(&file)?;
    let report = aidp_gateway::state_rebind::rebind(&database, &vault.root)?;
    Ok(CommandOutput::text(serde_json::to_string_pretty(&report)?))
}
