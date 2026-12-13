//! Constants for session git checkpoints and worktree rewind.

pub const REF_PREFIX: &str = "refs/aidp/checkpoints";
pub const BLOCKED_MAIN_WORKTREE: &str = "Rewind refusé : la session tourne sur le worktree principal non isolé. Utilisez un worktree dédié pour restaurer les fichiers sans risque.";
pub const BLOCKED_NOT_GIT: &str =
    "Rewind indisponible : le dossier de session n'est pas un dépôt Git.";
pub const BLOCKED_LIVE_SESSION: &str =
    "Interrompez ou terminez la session avant de rembobiner le worktree.";
pub const CHECKPOINT_NOT_FOUND: &str = "checkpoint introuvable pour ce tour";
pub const NOTE_CONVERSATION_NOT_REWOUND: &str = "Fichiers restaurés. Conversation non rembobinée : ce fournisseur ne supporte pas le retour conversationnel à un tour antérieur.";
pub const NOTE_CLAUDE_FORK_LIMIT: &str = "Fichiers restaurés et nouvelle session ouverte via Claude --resume --fork-session (limite CLI : l'historique Claude reprend depuis la fin de la session source, sans troncature au tour exact).";
