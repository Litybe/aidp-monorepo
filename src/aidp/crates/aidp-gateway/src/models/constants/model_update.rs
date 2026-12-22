//! File names, script location, arguments and messages for model update proposals.

pub const PROPOSAL_FILE_NAME: &str = "model-bump-proposal.json";
pub const SCRIPTS_DIR: &str = "scripts";
pub const SCRIPT_FILE_NAME: &str = "model_bump.py";
pub const PYTHON_PROGRAM: &str = "python";
pub const PYTHON3_PROGRAM: &str = "python3";
pub const APPLY_ARG: &str = "apply";
pub const IGNORE_ARG: &str = "ignore";
pub const MAP_FLAG: &str = "--map";
pub const INBOX_SEGMENT: &str = "inbox";
pub const MODEL_UPDATE_SEGMENT: &str = "model-update";
pub const DECIDE_SEGMENT: &str = "decide";
pub const DEFAULT_TITLE: &str = "Nouveau modèle disponible";
pub const APPLYING_DETAIL: &str = "Application en cours…";
pub const FAILED_DETAIL_FALLBACK: &str = "Échec de l’application.";
pub const INBOX_URGENCY: u8 = 3;
pub const NOT_FOUND_MESSAGE: &str = "aucune proposition de mise à jour de modèle";
pub const ALREADY_RUNNING_MESSAGE: &str = "une mise à jour de modèle est déjà en cours";
pub const ALREADY_DECIDED_MESSAGE: &str = "proposition déjà traitée";
pub const INVALID_BODY_MESSAGE: &str = "corps invalide : attendu {decision: apply|ignore, map?}";
pub const INVALID_MAP_MESSAGE: &str = "paire de remplacement non autorisée par la proposition";
pub const SCRIPT_MISSING_MESSAGE: &str = "script model_bump.py introuvable";
pub const PYTHON_MISSING_MESSAGE: &str = "exécutable python introuvable";
pub const SPAWN_FAILED_MESSAGE: &str = "échec du lancement du script model_bump.py";
pub const INTERRUPTED_MESSAGE: &str = "application interrompue par un redémarrage du daemon";
pub const SCRIPT_EXIT_PREFIX: &str = "model_bump.py a échoué : ";
