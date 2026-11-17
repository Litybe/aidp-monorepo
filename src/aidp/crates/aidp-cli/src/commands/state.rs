use super::CommandOutput;
use crate::args::StateOp;
use crate::ctx::Ctx;

const VAULT_REQUIRED: &str = "pass --vault <path> (the vault's new location)";

pub fn run(ctx: &Ctx, op: StateOp) -> anyhow::Result<CommandOutput> {
    match op {
        StateOp::Rebind { state_dir } => rebind(ctx, state_dir),
    }
}

fn rebind(ctx: &Ctx, state_dir: Option<std::path::PathBuf>) -> anyhow::Result<CommandOutput> {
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
    let _daemon_free = aidp_gateway::daemon_lock::DaemonLock::exclusive(&state_dir)?;
    let database = aidp_state::StateDb::shared(&file)?;
    let report = aidp_gateway::state_rebind::rebind(&database, &vault.root)?;
    Ok(CommandOutput::text(serde_json::to_string_pretty(&report)?))
}
