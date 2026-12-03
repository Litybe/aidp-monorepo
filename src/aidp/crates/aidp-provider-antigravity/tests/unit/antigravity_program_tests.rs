use aidp_testkit::{EnvGuard, TempWorkspace};

use super::antigravity_program;
use crate::models::constants::antigravity_launch::ANTIGRAVITY_BIN_ENV;

const PROGRAM: &str = "antigravity";

/// Port of THEIRS `antigravity_bin_override_is_used_when_it_is_a_file`.
#[test]
fn antigravity_bin_override_is_used_when_it_is_a_file() {
    let workspace = TempWorkspace::new("antigravity_bin_override");
    let binary = workspace.child("antigravity-stub");
    std::fs::write(&binary, "").unwrap();
    let _guard = EnvGuard::set(ANTIGRAVITY_BIN_ENV, binary.to_str().unwrap());
    assert_eq!(antigravity_program(PROGRAM, false).unwrap(), binary);
}

/// Port of THEIRS `antigravity_bin_override_that_is_not_a_file_is_refused`.
#[test]
fn antigravity_bin_override_that_is_not_a_file_is_refused() {
    let workspace = TempWorkspace::new("antigravity_bin_missing");
    let missing = workspace.child("absent");
    let _guard = EnvGuard::set(ANTIGRAVITY_BIN_ENV, missing.to_str().unwrap());
    let error = antigravity_program(PROGRAM, false).unwrap_err().to_string();
    assert!(error.contains(ANTIGRAVITY_BIN_ENV), "{error}");
}

/// New: the override wins over a configured program, an absolute program is kept, a relative
/// path is taken from the daemon's directory.
#[test]
fn an_absolute_program_is_kept_and_a_relative_path_follows_the_working_directory() {
    let _guard = EnvGuard::unset(ANTIGRAVITY_BIN_ENV);
    let absolute = std::env::temp_dir().join("custom-antigravity");
    assert_eq!(
        antigravity_program(absolute.to_str().unwrap(), false).unwrap(),
        absolute
    );
    let relative = format!("bin{}antigravity", std::path::MAIN_SEPARATOR);
    assert_eq!(
        antigravity_program(&relative, false).unwrap(),
        std::env::current_dir().unwrap().join(&relative)
    );
}

/// New: a bare name is found on `PATH`; with none the error names the override variable.
#[test]
fn a_bare_name_is_looked_up_on_path() {
    let workspace = TempWorkspace::new("antigravity_path_lookup");
    let directory = workspace.child("bin");
    std::fs::create_dir_all(&directory).unwrap();
    let binary = directory.join(if cfg!(windows) {
        "antigravity.cmd"
    } else {
        PROGRAM
    });
    std::fs::write(&binary, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    {
        let path = directory.to_str().unwrap();
        let _guard = EnvGuard::with(&[
            (ANTIGRAVITY_BIN_ENV, None),
            ("PATH", Some(path)),
            ("PATHEXT", Some(".cmd")),
        ]);
        assert_eq!(antigravity_program(PROGRAM, false).unwrap(), binary);
    }
    let empty = workspace.child("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let _guard = EnvGuard::with(&[
        (ANTIGRAVITY_BIN_ENV, None),
        ("PATH", Some(empty.to_str().unwrap())),
    ]);
    let error = antigravity_program(PROGRAM, false).unwrap_err().to_string();
    assert!(error.contains(ANTIGRAVITY_BIN_ENV), "{error}");
}

/// New: a program the entry names itself wins over the global override; one it leaves out does not.
#[test]
fn an_entry_program_wins_over_the_global_override() {
    let workspace = TempWorkspace::new("antigravity_pinned_program");
    let binary = workspace.child("antigravity-stub");
    std::fs::write(&binary, "").unwrap();
    let wrapper = workspace.child("wrapper");
    let _guard = EnvGuard::set(ANTIGRAVITY_BIN_ENV, binary.to_str().unwrap());
    assert_eq!(
        antigravity_program(wrapper.to_str().unwrap(), true).unwrap(),
        wrapper
    );
    assert_eq!(antigravity_program(PROGRAM, false).unwrap(), binary);
}
