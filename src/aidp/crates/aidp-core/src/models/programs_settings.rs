use crate::models::constants::settings_programs::{
    DEFAULT_GH_PROGRAM, DEFAULT_GIT_PROGRAM, DEFAULT_POWERSHELL_PROGRAM,
};
use crate::settings::trimmed_or;
use serde::{Deserialize, Serialize};

/// `programs:` section: the executables the tools launch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgramsSettings {
    /// Executable run for `git`.
    pub git: String,
    /// Executable run for the GitHub CLI.
    pub gh: String,
    /// Executable run for PowerShell.
    pub powershell: String,
}

impl ProgramsSettings {
    pub fn git(&self) -> &str {
        trimmed_or(&self.git, DEFAULT_GIT_PROGRAM)
    }

    pub fn gh(&self) -> &str {
        trimmed_or(&self.gh, DEFAULT_GH_PROGRAM)
    }

    pub fn powershell(&self) -> &str {
        trimmed_or(&self.powershell, DEFAULT_POWERSHELL_PROGRAM)
    }
}

impl Default for ProgramsSettings {
    fn default() -> Self {
        ProgramsSettings {
            git: DEFAULT_GIT_PROGRAM.to_string(),
            gh: DEFAULT_GH_PROGRAM.to_string(),
            powershell: DEFAULT_POWERSHELL_PROGRAM.to_string(),
        }
    }
}
