//! Resolve an executable on `PATH` without ever invoking a shell. Lives in
//! `aidp-core` so crates that cannot depend on `aidp-integrations` share one
//! implementation; `aidp-integrations` re-exports it unchanged.

use crate::models::constants::settings_programs::{
    DEFAULT_GH_PROGRAM, DEFAULT_GIT_PROGRAM, DEFAULT_POWERSHELL_PROGRAM, PROGRAM_GH, PROGRAM_GIT,
    PROGRAM_POWERSHELL, PROGRAM_POWERSHELL_EXE,
};
use crate::models::programs_settings::ProgramsSettings;

/// Map a logical program name (`git`, `gh`, `powershell`, `powershell.exe`) to
/// the configured executable; other names and a default setting pass through.
pub fn configured(program: &str, programs: &ProgramsSettings) -> String {
    let (wanted, default) = match program {
        PROGRAM_GIT => (programs.git(), DEFAULT_GIT_PROGRAM),
        PROGRAM_GH => (programs.gh(), DEFAULT_GH_PROGRAM),
        PROGRAM_POWERSHELL | PROGRAM_POWERSHELL_EXE => {
            (programs.powershell(), DEFAULT_POWERSHELL_PROGRAM)
        }
        _ => return program.to_string(),
    };
    if wanted == default {
        program.to_string()
    } else {
        wanted.to_string()
    }
}

/// [`configured`] against the current settings, read at call time.
pub fn configured_now(program: &str) -> String {
    configured(program, &crate::settings::current().programs)
}

/// Resolve `name` against `PATH` x `PATHEXT` (Windows) / `PATH` (elsewhere) and
/// return the first matching executable's absolute path. No shell is ever
/// invoked to do this resolution - a `cmd /C` fallback would hand Windows'
/// metacharacter interpretation (`&`, `|`, `^`, `<`, `>`) to argv content that
/// Rust otherwise escapes safely under MSVCRT rules.
pub fn resolve_program(name: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    resolve_program_in(&path_var, &exts, name)
}

/// Pure, environment-free core of [`resolve_program`], kept separate so tests
/// can drive it without mutating `PATH`/`PATHEXT`. Empty `PATH` entries are
/// skipped: joined onto `name` they would yield a relative path resolved in
/// the current directory, so a resolution can never return a relative path.
pub fn resolve_program_in(
    path_var: &std::ffi::OsStr,
    exts: &[String],
    name: &str,
) -> Option<std::path::PathBuf> {
    let has_ext = std::path::Path::new(name).extension().is_some();
    for dir in std::env::split_paths(path_var).filter(|d| !d.as_os_str().is_empty()) {
        if cfg!(windows) {
            if has_ext {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
            for ext in exts {
                let cand = dir.join(format!("{name}{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        } else {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "../tests/unit/program_tests.rs"]
mod tests;
