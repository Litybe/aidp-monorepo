//! Constants for session git checkpoints and worktree rewind.

pub const REF_PREFIX: &str = "refs/aidp/checkpoints";
pub const BLOCKED_MAIN_WORKTREE: &str = "Rewind refusé : la session tourne sur le worktree principal non isolé. Utilisez un worktree dédié pour restaurer les fichiers sans risque.";
pub const BLOCKED_NOT_GIT: &str =
    "Rewind indisponible : le dossier de session n'est pas un dépôt Git.";
pub const BLOCKED_LIVE_SESSION: &str =
    "Interrompez ou terminez la session avant de rembobiner le worktree.";
pub const SAFETY_TURN: u32 = u32::MAX;
pub const SAFETY_LABEL: &str = "etat avant rewind";
pub const GIT_SEPARATOR: &str = "--";
pub const MIN_SHA_CHARS: usize = 7;
pub const MAX_SHA_CHARS: usize = 64;
pub const MODE_WAIT_MS: u64 = 10_000;
pub const MODE_POLL_MS: u64 = 100;
pub const RELAUNCH_BREAKS_RUN: &str = "Session de workflow en cours : changer de modèle ou de mode la relancerait, et son étape échouerait.";
pub const MODE_PROMPT_PLAN: &str =
    "Passe en mode Plan (lecture seule) et propose un plan sans modifier les fichiers.";
pub const MODE_PROMPT_BUILD: &str =
    "Plan validé. Passe en mode Build et implémente les modifications.";
pub const MODEL_PROMPT: &str = "Le modèle ou l'effort a changé. Continue la tâche en cours.";
pub const FORK_PROMPT_DEFAULT: &str = "Bifurcation de session. Continue à partir de ce contexte.";
pub const FORK_TITLE_SUFFIX: &str = "(bifurcation)";
pub const REWIND_FORK_PROMPT_PREFIX: &str = "Worktree restauré au checkpoint du tour";
