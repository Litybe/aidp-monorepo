pub const AGENTIC_METHOD: &str = "## Méthode de travail agentic
- Utilise les skills ultracaveman, rtk et ponytail s'ils sont disponibles ; sinon applique leur principe : réponses courtes, sorties de commandes condensées, plus petit changement qui résout la tâche.
- Délègue la lecture, git, grep et les autres manipulations simples à des sous-agents sur le modèle le plus léger disponible, en effort bas.
- Délègue le développement à des sous-agents ou des sessions sur un modèle intermédiaire, en effort bas.
- Toi, tu orchestres. Sans sous-agent disponible, fais ces étapes toi-même, sans relire ce que tu as déjà lu.";
pub const BLOCK_START: &str = "<!-- aidp:agentic-method:start -->";
pub const BLOCK_END: &str = "<!-- aidp:agentic-method:end -->";
pub const RULES_FRONTMATTER: &str = "---\ntrigger: always_on\n---";
pub const GEMINI_HOME_ENV: &str = "GEMINI_HOME";
pub const GEMINI_HOME_DIR: &str = ".gemini";
pub const PLUGIN_DIR_PARTS: [&str; 3] = ["config", "plugins", "agy-fast"];
pub const RULES_DIR: &str = "rules";
pub const LOCAL_RULES_FILE: &str = "AGENTS.local.md";
pub const TEMP_RULES_PREFIX: &str = ".aidp-tmp-";
pub const PLUGIN_ABSENT_LOG: &str =
    "agy-fast plugin not installed: working method sent in the first message";
pub const RULES_WRITE_FAILED_LOG: &str =
    "agy-fast rules write failed: working method sent in the first message";
pub const FRONTMATTER_DELIMITER: &str = "---";
pub const TRIGGER_ALWAYS_ON: &str = "trigger: always_on";
pub const RULES_NOT_ALWAYS_ON: &str = "AGENTS.local.md exists without trigger: always_on";
