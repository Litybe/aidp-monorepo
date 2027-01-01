use super::launch;
use crate::config::Config;
use crate::launch_error::LaunchError;
use crate::spec::{desk_spec, Spec};

#[test]
fn a_missing_program_is_a_spawn_error_naming_it() {
    let missing = std::env::temp_dir().join("aidp-no-such-program");
    let program = missing.to_string_lossy().into_owned();
    let spec = Spec {
        program: program.clone(),
        stdout_file: None,
        stderr_file: None,
        ..desk_spec(&Config::in_dir(&missing))
    };
    let error = launch(&spec, false).err().unwrap();
    assert!(matches!(error, LaunchError::Spawn { .. }));
    assert!(error.to_string().starts_with(&format!("{program}: ")));
    assert!(std::error::Error::source(&error).is_some());
}
