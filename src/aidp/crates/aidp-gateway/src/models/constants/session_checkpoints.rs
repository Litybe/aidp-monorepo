//! Constants for session git checkpoints and worktree rewind.

pub const REF_PREFIX: &str = "refs/aidp/checkpoints";
pub const BLOCKED_MAIN_WORKTREE: &str = "Rewind refusé : la session tourne sur le worktree principal non isolé. Utilisez un worktree dédié pour restaurer les fichiers sans risque.";
pub const BLOCKED_NOT_GIT: &str =
    "Rewind indisponible : le dossier de session n'est pas un dépôt Git.";
pub const BLOCKED_LIVE_SESSION: &str =
    "Interrompez ou terminez la session avant de rembobiner le worktree.";
pub const BLOCKED_SHARED_CWD: &str =
    "Une autre session active partage ce dossier : terminez-la avant de rembobiner ou bifurquer.";
pub const BLOCKED_FORK_LIVE_SOURCE: &str =
    "La session source est active dans ce dossier : terminez-la avant de bifurquer.";
pub const SAFETY_TURN: u32 = u32::MAX;
pub const SAFETY_LABEL: &str = "etat avant rewind";
pub const GIT_SEPARATOR: &str = "--";
pub const MIN_SHA_CHARS: usize = 7;
pub const MAX_SHA_CHARS: usize = 64;
pub const MODE_WAIT_MS: u64 = 10_000;
pub const MODE_POLL_MS: u64 = 100;
pub const MODE_EXPECTED: &str = "mode attendu : plan ou build";
pub const MODE_PLAN_UNAVAILABLE: &str = "Mode Plan non disponible pour ce fournisseur.";
pub const MODE_NO_RESUME_ID: &str = "Impossible de changer de mode en cours de session : aucun identifiant de reprise fournisseur disponible.";
pub const RELAUNCH_BREAKS_RUN: &str = "Session de workflow en cours : changer de modèle ou de mode la relancerait, et son étape échouerait.";
pub const MODE_STOP_TIMEOUT: &str =
    "La session n'a pas pu être arrêtée à temps pour changer de mode.";
pub const MODE_PROMPT_PLAN: &str =
    "Passe en mode Plan (lecture seule) et propose un plan sans modifier les fichiers.";
pub const MODE_PROMPT_BUILD: &str =
    "Plan validé. Passe en mode Build et implémente les modifications.";
pub const MODEL_PROMPT: &str = "Le modèle ou l'effort a changé. Continue la tâche en cours.";
pub const MODE_NOTE_PLAN: &str = "Session reprise en mode Plan.";
pub const MODE_NOTE_BUILD: &str = "Session reprise en mode Build.";
pub const FORK_UNAVAILABLE: &str = "Bifurcation non disponible pour ce fournisseur.";
pub const FORK_NO_RESUME_ID: &str = "Identifiant de session fournisseur absent pour bifurquer.";
pub const FORK_PROMPT_DEFAULT: &str = "Bifurcation de session. Continue à partir de ce contexte.";
pub const FORK_TITLE_SUFFIX: &str = "(bifurcation)";
pub const REWIND_FORK_PROMPT_PREFIX: &str = "Worktree restauré au checkpoint du tour";
pub const CHECKPOINT_NOT_FOUND: &str = "checkpoint introuvable pour ce tour";
pub const NOTE_CONVERSATION_NOT_REWOUND: &str = "Fichiers restaurés. Conversation non rembobinée : ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.";
pub const NOTE_CLAUDE_FORK_LIMIT: &str = "Fichiers restaurés et nouvelle session ouverte via Claude --resume --fork-session (limite CLI : l'historique Claude reprend depuis la fin de la session source, sans troncature au tour exact).";
