use std::path::PathBuf;

use crate::models::state_db_missing::StateDbMissing;

/// The state directory given, else the default one, and its database file, which must exist.
pub(crate) fn existing_state_db(state_dir: Option<PathBuf>) -> anyhow::Result<(PathBuf, PathBuf)> {
    let state_dir = match state_dir {
        Some(dir) => dir,
        None => aidp_gateway_base::paths::state_dir()?,
    };
    let file = aidp_state::paths::db_path(&state_dir);
    if !file.is_file() {
        return Err(StateDbMissing { state_dir }.into());
    }
    Ok((state_dir, file))
}
