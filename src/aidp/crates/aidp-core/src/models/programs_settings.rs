use crate::models::constants::settings_programs::PROGRAM_POWERSHELL;
use crate::settings::trimmed_or;
use aidp_util::programs::{GH_PROGRAM as PROGRAM_GH, GIT_PROGRAM as PROGRAM_GIT};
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
        trimmed_or(&self.git, PROGRAM_GIT)
    }

    pub fn gh(&self) -> &str {
        trimmed_or(&self.gh, PROGRAM_GH)
    }

    pub fn powershell(&self) -> &str {
        trimmed_or(&self.powershell, PROGRAM_POWERSHELL)
    }
}

impl Default for ProgramsSettings {
    fn default() -> Self {
        ProgramsSettings {
            git: PROGRAM_GIT.to_string(),
            gh: PROGRAM_GH.to_string(),
            powershell: PROGRAM_POWERSHELL.to_string(),
        }
    }
}
