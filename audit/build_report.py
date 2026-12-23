"""Builds the AIDP duplication audit report and checks every file:line reference against the source."""
import html
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(r"W:/aidp-monorepo/.worktrees/audit-code")
OUT = ROOT / "audit" / "audit-duplications.html"
COMMIT = "0d79334e"
BASES = {"s": "src/aidp-studio/src/", "w": "src/", "r": ""}


def resolve(ref):
    kind, rest = ref.split(":", 1)
    loc, _, symbol = rest.partition("|")
    path, line = loc.rsplit(":", 1)
    if kind == "c":
        crate, inner = path.split("/", 1)
        path = f"src/aidp/crates/{crate}/src/{inner}"
    else:
        path = BASES[kind] + path
    return path, int(line), symbol


# id, zone, title, severity(bug|haute|moyenne|basse), size(S|M|L), refs, why, how, gain, risk
P = []


def add(*row):
    P.append(row)


# ---------------------------------------------------------------- écarts déjà visibles
add("E1", "Studio", "La même barre de quota dit deux choses opposées", "bug", "S",
    ["s:components/QuotasCard.tsx:33|QuotaBar", "s:components/ProviderUsageBar.tsx:52|QuotaBar", "s:lib/quotas.ts:88|levelOfRemaining", "s:lib/quotas.ts:27|minRemaining",
     "c:aidp-gateway/models/constants/subscription_quotas.rs:4|WARN_USED_FRACTION", "s:lib/gauge.ts:23|DEFAULT_LIMITS"],
    "Dans Budget, `QuotasCard` remplit la barre avec ce qui **reste**. Dans la barre du bas, `ProviderUsageBar` la remplit avec ce qui est **consommé**. La création de session affiche aussi le restant, écrit « quota 40 % » sans préciser. Une barre pleine veut donc dire « tout va bien » d'un côté et « quota épuisé » de l'autre. Il y a aussi trois jeux de seuils, en pourcentage consommé : 65 puis 85 dans le daemon, 60 puis 85 dans `levelOfRemaining`, et pour Claude les limites du dispatcher (par défaut 65 puis 80 sur 5 h, 75 puis 90 sur 7 j).",
    "**Décidé le 22 décembre.** Tout affiche le **consommé** : une barre pleine veut dire quota épuisé. Les seuils du daemon, 65 % et 85 %, valent pour tous, Claude compris. Un seul composant de jauge lit le niveau calculé par le daemon (`UsageLevel`) ; `levelOfRemaining` et le calcul de niveau de `gauge.ts` disparaissent. La création de session écrit « % utilisé ».",
    "Une lecture juste au premier coup d'œil, et un seul endroit où régler les seuils.",
    "Faible. L'affichage de Budget s'inverse : c'est voulu, mais visible. Avec les limites par défaut, le dispatcher s'arrête à 80 % sur 5 h alors que la jauge Claude reste orange jusqu'à 85 % : afficher à part « dispatcher en pause » si cela gêne.")
add("E2", "Contrat Rust / TS", "Un déclencheur du docteur n'existe pas dans le Studio", "bug", "S",
    ["c:aidp-gateway/models/enums/doctor_trigger.rs:18|BugsNotConverging", "s:api/types/doctor.ts:4|DoctorTrigger", "s:pages/issue/DoctorPanel.tsx:19|DOCTOR_TRIGGER"],
    "Rust connaît six déclencheurs, le type TypeScript recopié à la main cinq : `bugs_not_converging` manque. Le panneau affiche alors l'identifiant brut au lieu d'un libellé français, et TypeScript ne signale rien.",
    "Ajouter la valeur et son libellé tout de suite. Le point C1 supprime la cause.",
    "Libellé correct. C'est la preuve concrète que les types recopiés dérivent.",
    "Aucun.")
add("E3", "Studio", "Le statut « annulée » n'a pas de libellé dans la barre latérale", "bug", "S",
    ["s:components/Sidebar.tsx:172|STATUS_LABEL", "s:pages/sessions/SessionStatus.tsx:147|STATE_VIEW", "c:aidp-gateway/models/enums/session_status.rs:23|Cancelled"],
    "`Sidebar` a sa propre table de libellés alors qu'il importe déjà `sessionStateView`. Il y manque `cancelled`, donc la carte de survol affiche le mot anglais. D'autres textes divergent : « À répondre » contre « En attente de réponse », « Arrêt en cours » contre « Annulation… ».",
    "Supprimer `STATUS_LABEL` de `Sidebar` et utiliser `sessionStateView` partout. Garder à part les statuts des sessions distantes (`exited`).",
    "Un statut porte le même nom sur tous les écrans.",
    "Aucun.")
add("E4", "Studio", "Copier ne marche pas partout en http sur le réseau local", "bug", "S",
    ["s:components/ContextMenu.tsx:34|copyText", "s:pages/unity/fileTreeUtils.ts:315|copyToClipboard", "s:pages/unity/AgentRefActions.tsx:36|clipboard",
     "s:pages/sessions/ElementPreview.tsx:43|clipboard", "s:pages/issue/markdown.tsx:481|clipboard", "s:pages/memory/ModelCard.tsx:38|clipboard"],
    "`navigator.clipboard` n'existe pas hors https ou localhost, par exemple quand un téléphone ouvre le Studio par l'adresse du PC. Deux endroits ont chacun écrit un repli. Les autres n'en ont pas : `useCopy` ne fait rien sans prévenir, `AgentRefActions` lève une exception. Constaté à la lecture, pas reproduit sur un téléphone.",
    "Un seul `lib/clipboard.ts` avec `copyText()` et `useCopy()`, repli compris. Remplacer les appels directs des dix fichiers concernés.",
    "La copie marche partout, ou signale son échec.",
    "Faible.")
add("E5", "Rust", "La sauvegarde « atomique » de config.yaml efface le fichier avant de le remplacer", "bug", "S",
    ["c:aidp-gateway/dispatcher.rs:681|write_text_atomic", "c:aidp-gateway/store.rs:129|write_text", "c:aidp-cli/commands/shared.rs:86|write_atomic", "c:aidp-unity/bridge_file.rs:18|write_atomic"],
    "`write_text_atomic` supprime la cible, puis renomme le fichier temporaire. Un arrêt entre les deux laisse le projet sans `config.yaml`. La suppression est inutile : `std::fs::rename` remplace déjà la cible sous Windows. Trois autres versions existent, dont deux avec un nom temporaire fixe, donc deux écritures simultanées peuvent se gêner.",
    "Garder la version de `store.rs` (nom temporaire unique, nettoyage en cas d'échec), la déplacer dans une crate basse, supprimer les trois autres.",
    "Plus de risque de perdre la configuration, et une seule écriture sûre à tester.",
    "Faible.")
add("E6", "Rust", "Une fenêtre noire clignote : Unity en mode batch en est une source", "bug", "S",
    ["c:aidp-unity/batch.rs:85|Command::new", "r:skill/scripts/unity_batch.py:209|creationflags", "c:aidp-unity/git.rs:9|Command::new", "c:aidp-provider-gemini/models/constants/gemini_launch.rs:21|CREATE_NO_WINDOW",
     "c:aidp-provider-antigravity/antigravity_usage.rs:58|Command::new", "c:aidp-provider-hermes/hermes_catalog.rs:141|Command::new", "c:aidp-gateway/hermes_cron.rs:99|Command::new"],
    "**Corrigé après relecture.** L'audit accusait les lancements du daemon qui oublient l'option de masquage. C'est peu probable : le launcher et `start-daemon.ps1` donnent au daemon une console cachée, dont ses enfants héritent. Une surveillance des fenêtres a en revanche surpris `Unity.exe`, lancé par des scripts Python, ouvrir une console pendant environ 0,02 s, quatre fois en vingt minutes. Aucun autre programme n'a été pris. Unity est un programme graphique : Windows ignore pour lui `CREATE_NO_WINDOW`, l'option que `unity_batch.py` utilise déjà. Les scripts exacts n'ont pas été identifiés et d'autres sources restent possibles. À part, `aidp-unity/git.rs` ignore le chemin de git choisi dans les réglages.",
    "Essayer de lancer Unity avec une fenêtre de départ masquée (`STARTUPINFO`, `SW_HIDE`), à vérifier avec la même surveillance avant de l'adopter dans `unity_batch.py` et `aidp-unity/batch.rs`. Corriger le chemin de git. Uniformiser les autres lancements avec R2 : utile si le daemon tourne un jour sans console, mais ce n'est pas la cause.",
    "Traiter la fenêtre réellement vue, au lieu de modifier des lancements qui n'y sont pour rien.",
    "Faible. Le remède pour Unity est une piste, pas encore essayée.")
add("E7", "Rust", "Un correctif présent chez deux fournisseurs manque chez Gemini", "bug", "S",
    ["c:aidp-provider-antigravity/antigravity_turns.rs:259|try_recv", "c:aidp-provider-hermes/hermes_turns.rs:309|try_recv", "c:aidp-provider-gemini/gemini_turns.rs:212|read_turn"],
    "À la fin d'un tour, Antigravity et Hermes vident les lignes encore en attente avant de rendre la main. La copie Gemini ne le fait pas et peut perdre la fin d'une réponse. La fenêtre est étroite, et je n'ai pas reproduit la perte.",
    "Reprendre les trois lignes tout de suite. Le point R1 supprime la cause.",
    "Même fiabilité pour les trois fournisseurs.",
    "Aucun.")

# ---------------------------------------------------------------- contrat
add("C1", "Contrat Rust / TS", "97 types TypeScript recopiés à la main depuis Rust", "haute", "L",
    ["s:pages/unity/inspectTypes.ts:1|IssueSeverity", "s:api/types/providers.ts:25|ProviderView", "s:api/types/flows.ts:25|StepState", "s:api/types.ts:47|BudgetVerdict", "c:aidp-api-types/models/enums/update_when.rs:7|UpdateWhen"],
    "Le dépôt a déjà la bonne solution : `aidp-api-types` génère une quarantaine de fichiers TypeScript, avec un test. Mais 97 autres types du Studio reproduisent à la main une structure Rust, dont tout `inspectTypes.ts` (471 lignes). Une dérive est avérée (E2). D'autres champs Rust sont absents côté TypeScript, comme `sessionPickable` et `voice` de `ProviderView` : peut-être voulu, mais rien ne le dit.",
    "**Décidé le 22 décembre :** générer tous les types échangés avec le daemon, une famille par PR : Unity d'abord (les structures sont presque toutes identiques), puis flows, providers, budget, runs. Les réponses construites en `json!` (422 usages dans le gateway) seront toutes remplacées par des structures, dans un chantier à part.",
    "Renommer un champ Rust casse la compilation du Studio au lieu de casser l'écran. Une famille de bugs disparaît.",
    "Moyen : large mais mécanique. À faire par lots, chaque lot vérifié par `tsc` et les tests.")
add("C2", "Contrat Rust / TS", "Le launcher redéclare le fichier de mise à jour du daemon", "moyenne", "S",
    ["w:aidp-launcher/src/update_watch.rs:42|When", "w:aidp-launcher/src/update_watch.rs:49|ApplyFile", "c:aidp-gateway/models/update_apply_file.rs:6|UpdateApplyFile"],
    "Le daemon écrit `apply.json`, le launcher le lit, et chacun a sa définition. Un champ ajouté d'un seul côté peut bloquer une mise à jour.",
    "Mettre `UpdateApplyFile` dans `aidp-api-types` et en faire dépendre le launcher par chemin. Cette crate n'a que `serde` comme dépendance obligatoire.",
    "Le format de mise à jour est vérifié à la compilation.",
    "Faible.")
add("C3", "Contrat Rust / TS", "Les couleurs du launcher sont recopiées depuis le CSS du Studio", "basse", "S",
    ["w:aidp-launcher/src/theme.rs:32|palette", "w:aidp-studio/src/index.css:61|color-canvas"],
    "Quatorze couleurs, en clair et en sombre, sont recopiées à la main. Elles concordent aujourd'hui, mais rien ne le garantit.",
    "Un test du launcher qui lit `index.css` et compare. Plus simple qu'un générateur pour quatorze valeurs.",
    "Changer une couleur dans un seul fichier fait échouer le test au lieu de désaccorder les applications.",
    "Aucun.")

# ---------------------------------------------------------------- rust
add("R1", "Rust", "Trois fournisseurs qui sont le même code copié", "haute", "L",
    ["c:aidp-provider-antigravity/antigravity_turns.rs:236|read_turn", "c:aidp-provider-gemini/gemini_turns.rs:212|read_turn", "c:aidp-provider-hermes/hermes_turns.rs:286|read_turn",
     "c:aidp-provider-antigravity/antigravity_launch.rs:161|antigravity_process_spec", "c:aidp-provider-gemini/gemini_program.rs:13|gemini_program", "c:aidp-provider-hermes/models/hermes_session.rs:14|HermesSession"],
    "Une fois les noms neutralisés, `*_turns.rs` est identique à plus de 90 % entre les trois, et `*_program.rs` à 100 %. Sessions, états, phases et signaux de sortie sont les mêmes. Environ 1 970 lignes sont redondantes. Un correctif doit être porté trois fois, et E7 montre qu'on en oublie. C'est la plus grosse duplication du dépôt.",
    "**Décidé le 22 décembre :** une crate `aidp-provider-stdio` qui porte la session, la lecture de la sortie et l'annulation. Le lancement reste propre à chaque fournisseur, car les `*_launch.rs` ne se ressemblent qu'à 58-67 %, comme son traducteur d'événements, ses arguments et ses constantes. Migrer un fournisseur à la fois. Claude et le mode ACP de Hermes restent à part, car ils fonctionnent autrement.",
    "Moins que les 1 500 à 1 900 lignes estimées au départ, puisque le lancement reste séparé. Un nouveau fournisseur devient un traducteur et une configuration.",
    "Moyen : c'est le cœur des sessions. Les tests existants des trois crates servent de filet, un fournisseur migré à la fois.")
add("R2", "Rust", "Git et gh : une vingtaine de petites fonctions qui font la même chose", "haute", "M",
    ["c:aidp-core/git.rs:49|run_git_capture", "c:aidp-gateway/changes.rs:155|run_git", "c:aidp-gateway/session_checkpoints.rs:113|run_git", "c:aidp-gateway/worktrees.rs:324|fn git", "c:aidp-cli/commands/flow.rs:444|git_output",
     "c:aidp-cli/commands/skill_rules.rs:42|git_output", "c:aidp-integrations/branch_publish.rs:390|git_output", "c:aidp-unity/git.rs:15|pub fn git", "c:aidp-integrations/pr_detail.rs:107|run_gh", "c:aidp-integrations/pr_writes.rs:50|run_gh"],
    "Chaque module a sa façon d'appeler git : certaines nettoient la sortie, d'autres non, certaines rendent une erreur, d'autres rien. `run_gh` existe en double, au caractère près, dans la même crate. Certaines passent par `ProcessRunner`, d'autres l'évitent, donc ne se simulent pas en test et perdent les réglages communs.",
    "Un client `GitClient` et un client `GhClient` dans `aidp-core`, construits sur `ProcessRunner`, avec trois méthodes claires : sortie, sortie facultative, succès. Migrer crate par crate.",
    "Mêmes erreurs, même délai, même console masquée partout.",
    "Moyen : garder la différence entre sortie nettoyée et brute, car `git status --porcelain` commence par une espace significative.")
add("R3", "Rust", "Attendre un processus avec délai : réécrit au moins huit fois", "moyenne", "M",
    ["c:aidp-gateway/automation_command.rs:129|try_wait", "c:aidp-gateway/health.rs:248|try_wait", "c:aidp-gateway/hermes_cron.rs:108|try_wait", "c:aidp-gateway/update_source.rs:42|try_wait",
     "c:aidp-gateway/doctor/actions.rs:310|try_wait", "c:aidp-unity/process.rs:19|try_wait", "c:aidp-provider-claude/claude_oneshot.rs:49|try_wait"],
    "Même boucle partout : lancer, vérifier, dormir, tuer au bout du délai. Intervalles et façon de tuer diffèrent. Certaines ne tuent que le processus direct et peuvent laisser des enfants en vie.",
    "Une fonction `run_with_timeout(spec, délai)` dans `process_runner.rs`, qui rend la sortie, le code et l'information « délai dépassé », et tue toute l'arborescence.",
    "Moins de processus orphelins et des délais qui se comportent partout pareil.",
    "Moyen : bien relire les cas qui lisent la sortie au fil de l'eau.")
add("R4", "Rust", "Une fonction de 2 198 lignes traite presque toute l'API", "haute", "L",
    ["c:aidp-gateway/http.rs:3472|fn route", "c:aidp-gateway/http.rs:3498|catalog::handle", "c:aidp-gateway/http.rs:3573|http_routes::handle"],
    "`route()` contient 164 cas, précédés de 17 modules interrogés l'un après l'autre. Ces modules ne rendent pas tous le même type. Pour savoir qui répond à une adresse, il faut tout parcourir. `http.rs` fait 5 677 lignes et tout ajout d'API y passe, donc les branches parallèles s'y heurtent.",
    "**Décidé le 22 décembre :** une règle interdit dès maintenant d'ajouter des routes dans `route()`, puis on découpe. Poursuivre le découpage déjà commencé : un module par domaine (sessions, tickets, PR, runs, projets), tous avec la même signature et le même type de réponse, `ApiReply`. `route()` ne fait plus qu'aiguiller. Pas de nouveau framework.",
    "On trouve une route en quelques secondes. Moins de conflits entre worktrees, et des modules testables seuls.",
    "Moyen : l'ordre des cas compte. Déplacer un domaine par PR, sans rien changer d'autre.")
add("R5", "Rust", "Quatre définitions de l'état d'un run", "haute", "M",
    ["c:aidp-core/models/enums/run_status.rs:6|RunStatus", "c:aidp-gateway/runs.rs:40|RunStatus", "c:aidp-gateway/models/enums/native_run_status.rs:6|NativeRunStatus", "c:aidp-flows/models/enums/pipeline_run_status.rs:7|PipelineRunStatus"],
    "Deux types s'appellent `RunStatus` avec des valeurs différentes. Le même état s'écrit `in_progress` ou `running`, `awaiting_gate` ou `waiting_gate`. `PipelineRunStatus` accepte les deux orthographes pour s'en sortir. À chaque comparaison, il faut savoir de quel monde vient la valeur.",
    "**Décidé le 22 décembre :** unifier dans le code Rust sans changer les mots écrits ou affichés, car `in_progress` et `awaiting_gate` figurent aussi dans la documentation du skill. `NativeRunStatus` devient la référence, placée dans une crate basse ; la conversion vers les anciens mots se fait aux entrées et aux sorties. `runs.rs` renomme le sien en `StageDisplayStatus` s'il reste utile.",
    "Un état, un nom. Moins d'erreurs dans les flows et le docteur.",
    "Moyen à élevé : ces valeurs sont en base et dans les journaux. Ne jamais changer les codes numériques.")
add("R6", "Rust", "Trois types d'erreur presque identiques", "moyenne", "M",
    ["c:aidp-gateway/session_error.rs:11|SessionError", "c:aidp-tickets/ticket_error.rs:9|TicketError", "c:aidp-integrations/integration_error.rs:9|IntegrationError", "c:aidp-core/errors.rs:4|Error", "c:aidp-core/models/enums/error_kind.rs:4|ErrorKind"],
    "Mêmes variantes et même correspondance vers `ErrorKind` dans trois crates, plus une quatrième liste proche dans `aidp-core`. `ErrorKind` a été ajouté pour les rapprocher, son commentaire le dit, mais les copies sont restées.",
    "**Décidé le 22 décembre :** à faire. Un seul `DomainError { kind, message, source }` dans `aidp-core`. Garder `IntegrationError` seulement pour ce qu'il a en propre : `BaseConflict` et la variable d'environnement manquante.",
    "Un nouveau type d'erreur se déclare une fois et la conversion en statut HTTP devient unique.",
    "Moyen : des appels retrouvent l'erreur par `downcast_ref`, à migrer ensemble.")
add("R7", "Rust", "Les valeurs d'un ticket décrites jusqu'à quatre fois", "moyenne", "M",
    ["c:aidp-tickets/model.rs:28|Status", "c:aidp-tickets/models/enums/cli_kind.rs:12|StatusToken", "c:aidp-cli/models/ticket_args.rs:6|StatusArg", "c:aidp-gateway/http.rs:2730|parse_ticket_status", "c:aidp-gateway/http.rs:2746|parse_ticket_source"],
    "Le statut a son type, un `StatusToken` pour le texte tapé, un `StatusArg` pour la ligne de commande et une fonction de lecture dans le gateway. Même chose pour la source ; priorité, type et track ont un double. Un statut ajouté demande quatre modifications.",
    "**Décidé le 22 décembre :** à faire. Implémenter `FromStr` une fois sur les vrais types dans `aidp-tickets`, avec les orthographes tolérées. La CLI et le gateway l'utilisent. Faire de même pour `DiffSideArg`, `RouteKindArg`, `BotsArg` et `ReviewEventArg`.",
    "La ligne de commande et l'API acceptent exactement les mêmes mots.",
    "Faible : vérifier que l'aide de la CLI liste toujours les valeurs.")
add("R8", "Rust", "Petits modèles de données en double", "moyenne", "S",
    ["c:aidp-agents/models/token_usage.rs:5|TokenUsage", "c:aidp-gateway/models/token_usage.rs:5|TokenUsage", "c:aidp-gateway/ticket_cost.rs:24|TokenTotals", "c:aidp-core/tokens.rs:6|TokenUsage",
     "c:aidp-core/models/enums/diff_side.rs:6|DiffSide", "c:aidp-integrations/models/enums/diff_side.rs:6|DiffSide", "c:aidp-gateway/models/native_run_request.rs:11|NativeRunRequest", "c:aidp-gateway/models/native_run_start.rs:12|StartNativeRun"],
    "Les jetons ont quatre structures, le côté d'un diff deux types identiques, l'emplacement d'une remarque deux. `NativeRunRequest` et `StartNativeRun` partagent 21 champs recopiés un par un.",
    "**Décidé le 22 décembre :** à faire. Garder une version de chaque dans la crate la plus basse. Pour le lancement, inclure la requête dans la structure interne au lieu de recopier ses champs.",
    "Un champ de lancement s'ajoute à un endroit et ne peut plus être oublié dans la copie.",
    "Faible : `FindingLocation` a une valeur par défaut d'un seul côté, à conserver.")
add("R9", "Rust", "Petites fonctions utilitaires réécrites partout", "moyenne", "M",
    ["c:aidp-gateway/http.rs:2287|urldecode", "c:aidp-gateway/path_segments.rs:26|decode", "c:aidp-gateway/static_ui.rs:195|percent_decode", "c:aidp-provider-antigravity/antigravity_sessions.rs:143|percent_decode", "c:aidp-provider-claude/mcp_provider.rs:128|decode_query",
     "c:aidp-gateway/health.rs:582|now_iso", "c:aidp-gateway/time.rs:3|now_iso", "c:aidp-core/kg.rs:645|now_iso", "c:aidp-core/run/db.rs:44|millis_of", "c:aidp-gateway/doctor/detect.rs:57|millis_of",
     "c:aidp-core/vault.rs:528|home_dir", "c:aidp-state/paths.rs:15|home_dir", "c:aidp-core/skills.rs:48|dirs_home"],
    "Six décodages d'URL, au moins six façons de garder la fin d'un texte, quatre lectures de date en millisecondes, trois recherches du dossier utilisateur. Le plus gênant : trois `now_iso` qui n'écrivent pas la même chose (secondes, millisecondes, ou précision complète avec `+00:00`). Comparer ces dates comme du texte peut donner un mauvais ordre.",
    "**Décidé le 22 décembre :** une crate `aidp-util` sans dépendance interne, avec `text`, `time`, `url` et `paths`. `aidp-agents` doit rester une feuille selon les règles du dépôt : adapter cette règle pour autoriser `aidp-util`.",
    "Un format de date unique, et une réponse évidente à « où mettre cette fonction ? ».",
    "Faible, sauf les décodages d'URL : `+` vaut espace dans une requête, pas dans un chemin. Prévoir deux fonctions nommées.")
add("R10", "Rust", "Sept lecteurs d'en-tête Markdown aux règles différentes", "moyenne", "M",
    ["c:aidp-core/knowledge.rs:1002|frontmatter", "c:aidp-core/skill_compat.rs:14|frontmatter", "c:aidp-gateway/slash_commands.rs:162|frontmatter", "c:aidp-memory/knowledge_note.rs:14|split_frontmatter", "c:aidp-tickets/note.rs:296|split_frontmatter", "c:aidp-memory/chunking/markdown.rs:68|frontmatter_end"],
    "Selon le lecteur, la marque BOM et les fins de ligne Windows sont acceptées ou non. Celui de `slash_commands.rs` s'arrête sur toute ligne qui commence par `---`. Une même note du Vault peut donc être lue par un module et ignorée par un autre.",
    "Un seul `split_frontmatter(texte)` qui rend l'en-tête et le corps, testé avec BOM, fins de ligne Windows et en-tête non fermé. Chaque module garde sa lecture YAML.",
    "Une note est valide partout ou nulle part.",
    "Faible : comparer les résultats sur tout le Vault avant de basculer.")
add("R11", "Rust", "344 noms de constantes déclarés dans plusieurs fichiers", "moyenne", "M",
    ["c:aidp-gateway/run_files.rs:13|API_PREFIX", "c:aidp-gateway/unity_inspect.rs:30|API_PREFIX", "c:aidp-gateway/doctor/http_routes.rs:10|API_PREFIX", "c:aidp-cli/ctx.rs:9|SKILL_ROOT_ENV", "c:aidp-gateway/sessions.rs:89|SKILL_ROOT_ENV", "c:aidp-gateway/models/enums/api_status.rs:7|ApiStatus"],
    "344 constantes ont même nom et même valeur dans plusieurs fichiers, soit 511 déclarations en trop. Celles qui comptent : variables d'environnement (`AIDP_SKILL_ROOT` six fois), dossiers (`Pipelines`, `.aidp`), adresses d'API, et 68 constantes de statut HTTP alors que `ApiStatus` existe déjà.",
    "Centraliser seulement ce qui est partagé par contrat : `env`, `paths` et `routes`. Remplacer les statuts HTTP par `ApiStatus`. Laisser locaux les mots banals comme `\"name\"` ou `\"status\"`.",
    "Renommer un dossier ou une variable devient une seule modification.",
    "Faible, mais beaucoup de fichiers : à faire crate par crate.")
add("R12", "Rust", "Quatre petits stockages de PR écrits sur le même patron", "moyenne", "S",
    ["c:aidp-gateway/pr_marks.rs:18|read_marks", "c:aidp-gateway/pr_viewed.rs:21|read_viewed", "c:aidp-gateway/pr_drafts.rs:23|read_drafts", "c:aidp-gateway/pr_attention.rs:20|read_file"],
    "Même structure, même verrou, même lecture tolérante. Mais seul `pr_marks` refuse d'écraser un fichier illisible. Les trois autres lisent un fichier abîmé comme vide, puis réécrivent par-dessus à la prochaine sauvegarde : brouillons et marques sont perdus.",
    "**Décidé le 22 décembre : passe dans le lot 1.** Un `JsonStore<T>` générique avec `read` et `update`, qui reprend la protection de `pr_marks`.",
    "Les brouillons de revue sont protégés, et un nouveau stockage tient en dix lignes.",
    "Faible.")
add("R13", "Rust", "Blocs répétés dans le docteur et l'exécuteur de flows", "basse", "S",
    ["c:aidp-gateway/doctor/actions_git.rs:143|resolve_meta_conflict", "c:aidp-gateway/doctor/actions.rs:572|checkout_for", "c:aidp-gateway/flows/executor.rs:1675|retry_project_when_free", "c:aidp-gateway/automations.rs:357|sleep_unless_stopped", "c:aidp-gateway/dispatcher.rs:244|sleep_unless_stopped"],
    "Trois actions du docteur répètent le même préambule : trouver le clone, refuser les branches protégées, récupérer, vérifier. Une version écrit le contrôle de branche en entier au lieu d'appeler `forbidden()`. L'exécuteur répète trois fois l'envoi de `Event::Retry`.",
    "Extraire `prepare_branch(target)` et `send_retry(key, step)`. Partager `sleep_unless_stopped`.",
    "La protection des branches est écrite une seule fois. C'est le vrai intérêt.",
    "Faible.")
add("R14", "Rust", "56 fonctions de plus de 100 lignes", "moyenne", "L",
    ["c:aidp-gateway/session_launch.rs:14|launch", "c:aidp-gateway/session_agent_events.rs:92|apply_agent_event", "c:aidp-gateway/automations.rs:1053|run_automation", "c:aidp-core/compose.rs:131|expand_inner", "c:aidp-gateway/dispatcher.rs:1449|tick_inner"],
    "`launch` fait 567 lignes, `apply_agent_event` 312, `run_automation` 293. Elles mélangent validation, calcul et écriture, donc un essai isolé est difficile et une modification demande de tout relire.",
    "Ne pas lancer de grand chantier. Découper `launch` et `run_automation` en étapes nommées, puis les autres quand on y touche.",
    "Changements plus sûrs sur les chemins les plus modifiés.",
    "Moyen : aucun changement de comportement dans la même PR.")
add("R15", "Rust", "Code qui ne sert plus", "basse", "S",
    ["c:aidp-integrations/gh.rs:301|pr_list_mine", "c:aidp-integrations/gh.rs:378|sonar_check", "c:aidp-integrations/lib.rs:76|jira_b64", "c:aidp-gateway/automations.rs:1637|handle_github", "c:aidp-gateway/run_costs.rs:156|balances", "c:aidp-core/models/constants/obsidian.rs:4|FM_AGENT"],
    "17 fonctions et 63 constantes n'apparaissent qu'à leur déclaration dans le code de production. Recherche par nom : une macro peut en cacher un usage.",
    "Retirer chaque élément après vérification par la compilation et les tests.",
    "Moins de fausses pistes à la lecture, pour toi comme pour les agents.",
    "Faible.")

# ---------------------------------------------------------------- studio
add("S1", "Studio", "388 boutons et aucun composant Button", "haute", "L",
    ["s:components/ui/classes.ts:18|BUTTON", "s:components/DeskTitleBar.tsx:24|BUTTON", "s:pages/memory/MemoryDetail.tsx:8|BUTTON", "s:components/ImageLightbox.tsx:11|BTN", "s:pages/settings/providersParts.tsx:9|BTN", "s:components/ui/classes.ts:51|SBTN_PRIMARY"],
    "Chaque bouton assemble ses classes à la main. 136 n'utilisent aucune constante de style et présentent 116 styles différents. `BUTTON` et `BTN` désignent plusieurs choses selon le fichier, et `SBTN_*` n'est qu'un second nom de `BUTTON_*`. Taille tactile, état occupé et libellé accessible dépendent de chaque auteur.",
    "**Décidé le 22 décembre :** migration page par page, une PR par famille d'écrans, avec captures avant et après. **Bibliothèque retenue :** shadcn/ui sur Base UI, avec d'abord un essai sur une seule page (voir `audit/comparatif-composants.html`). Le code des composants est copié dans le dépôt, donc lisible et modifiable par Claude, et un skill et un serveur MCP officiels existent. Garder les couleurs, les classes et l'`Icon` du Studio. Un composant `Button` avec `variant` (primary, secondary, soft, ghost, danger), `size` (sm, md, touch), `icon` et `pending`, plus `IconButton` au libellé obligatoire. Migrer par page, en commençant par les réglages et les sessions.",
    "Changer l'apparence des boutons : un fichier. Un nouvel écran est cohérent sans effort.",
    "Moyen : petites différences visuelles à valider par captures, page par page.")
add("S2", "Studio", "55 listes déroulantes et aucun composant Select", "haute", "M",
    ["s:components/ui/classes.ts:15|SELECT", "s:pages/art/ArtPage.tsx:135|FIELD", "s:pages/board/BoardMobile.tsx:147|FIELD", "s:pages/memory/MemoryPage.tsx:27|select", "s:components/run/GlobalRunDialog.tsx:153|select", "s:components/run/fields.tsx:9|Field", "s:pages/settings/settingsParts.tsx:64|Field"],
    "Certaines utilisent `SELECT`, d'autres `INPUT`, d'autres encore un `FIELD` local. Hauteur, flèche et marge varient. Deux composants `Field` coexistent avec des options différentes. `FIELD`, `INPUT` et `TOUCH` ont plusieurs définitions.",
    "`Select`, `TextInput`, `TextArea` et `Field` dans `components/ui/`. Garder la vraie balise `select` : elle est accessible et ouvre le sélecteur natif sur Android.",
    "Des formulaires identiques partout, avec aide et erreur au même endroit.",
    "Faible.")
add("S3", "Studio", "14 fenêtres flottantes, chacune avec son propre code", "haute", "M",
    ["s:components/Sidebar.tsx:93|dialog", "s:components/Sidebar.tsx:153|menu", "s:components/ContextMenu.tsx:131|Escape", "s:pages/sessions/ModelEffortPicker.tsx:33|onDown", "s:pages/sessions/SessionMobileHeader.tsx:56|onDown", "s:components/run/Modal.tsx:57|dialog", "s:components/BottomSheet.tsx:33|dialog"],
    "Fermer avec Échap, fermer au clic extérieur, se placer sans sortir de l'écran : ce code est recopié à chaque fois. `BottomSheet` se déclare modal mais, contrairement à `Modal`, laisse la touche Tab sortir vers la page derrière.",
    "**Déjà commencé sur `origin/main`** depuis l'audit : `useDismiss`, `ui/Popover` et `PopoverItem` existent et servent dans quatre fichiers des sessions. Il reste à y migrer les autres menus et à créer un `Dialog` avec deux présentations : centrée et feuille mobile.",
    "Clavier et focus corrects partout. Un nouveau menu tient en quelques lignes.",
    "Moyen : tester au clavier, sur téléphone et dans Desk.")
add("S4", "Studio", "Cinq barres d'onglets, une seule utilisable au clavier", "moyenne", "S",
    ["s:pages/issue/TabBar.tsx:20|TabBar", "s:components/TabBar.tsx:22|TabBar", "s:pages/unity/UnityPage.tsx:206|tablist", "s:pages/inbox/InboxPage.tsx:329|tablist", "s:pages/sessions/SessionSidePanel.tsx:135|tablist"],
    "`pages/issue/TabBar` est complet : flèches, Début, Fin. Unity et l'Inbox refont la leur sans clavier. Et `components/TabBar` porte le même nom alors que c'est la navigation du téléphone.",
    "Déplacer la version complète en `ui/Tabs` avec deux styles, l'utiliser pour Unity, l'Inbox et le panneau de session. Renommer l'autre `MobileNav`. La barre d'onglets de Desk reste à part.",
    "Navigation homogène et accessible, et plus de confusion de noms.",
    "Faible.")
add("S5", "Studio", "Deux fonctions apiSend qui ne réagissent pas pareil", "haute", "M",
    ["s:api/actions.ts:41|apiSend", "s:api/send.ts:102|apiSend", "s:api/actions.ts:53|actionListener", "s:api/actions.ts:16|isNotFound", "s:api/send.ts:131|isMissing"],
    "Celle de `actions.ts` rafraîchit les données après succès, mais ignore les erreurs champ par champ. Celle de `send.ts` fait l'inverse. Choisir le mauvais import donne un écran qui ne se met pas à jour ou une erreur sans détail. Même écart pour « route absente » : l'une accepte 404 et 405, l'autre 404 seulement.",
    "**Décidé le 22 décembre :** un seul `api/http.ts` pour lire, envoyer et traduire les erreurs. Le rafraîchissement ciblé s'applique à tous les envois, et les rafraîchissements manuels devenus inutiles sont retirés.",
    "Plus de choix piégé. Les écrans se mettent à jour quelle que soit la méthode.",
    "Moyen : des écrans rafraîchissent déjà à la main, éviter les doubles requêtes.")
add("S6", "Studio", "Pas de couleur d'alerte, donc chacun prend la sienne", "moyenne", "S",
    ["s:components/ui/classes.ts:33|warn", "s:pages/unity/UnityBuildTab.tsx:26|amber", "s:components/run/fields.tsx:14|amber", "s:lib/quotas.ts:73|WARN_COLOR", "s:components/ui/classes.ts:39|violet", "s:components/Sidebar.tsx:41|violet"],
    "Le ton `warn` utilise la couleur d'accent, donc le vert, comme `ok`. Une alerte ne se distingue pas d'un succès. Les pages contournent avec `amber-500` ou une couleur en dur : 14 fichiers utilisent la palette brute, qui ne suit pas le thème clair. Le violet, exclu par la charte, existe encore dans `classes.ts` et `Sidebar.tsx`.",
    "**Décidé le 22 décembre :** l'ambre des sessions en attente, `#fbbf24` en sombre et `#b45309` en clair. Ajouter `--color-warn` avec ces deux valeurs, remplacer les couleurs brutes par des jetons, supprimer le ton `violet` (aucun usage trouvé). Pour l'icône violette de `Sidebar`, prévoir une couleur de remplacement pour les choix déjà enregistrés.",
    "Une alerte se voit, et les deux thèmes sont corrects.",
    "Faible : changement visible, à valider ensemble.")
add("S7", "Studio", "Nombres et tailles formatés différemment selon la page", "moyenne", "S",
    ["s:lib/format.ts:23|formatTokens", "s:components/BarChart.tsx:10|formatTokens", "s:pages/sessions/SessionDetails.tsx:24|formatTokens", "s:lib/format.ts:33|formatBytes", "s:pages/unity/queries.ts:222|formatBytes", "s:lib/gauge.ts:65|formatCountdown"],
    "Trois `formatTokens` donnent trois écritures du même nombre, et l'import automatique peut choisir le mauvais. `formatBytes` est en double. `formatCountdown` et `formatDuration` font presque la même chose.",
    "Tout dans `lib/format.ts`, avec une option pour l'unité.",
    "Le même nombre s'écrit pareil partout.",
    "Aucun.")
add("S8", "Studio", "Six petits stockages locaux écrits à la main", "basse", "S",
    ["s:api/auth.ts:84|subscribe", "s:components/ProjectSelector.tsx:18|subscribe", "s:lib/theme.ts:60|subscribe", "s:api/uiPrefs.ts:150|subscribeUiPrefs", "s:lib/store.ts:4|Store"],
    "Six fichiers gèrent chacun leur liste d'abonnés ; plusieurs refont aussi la lecture protégée de `localStorage`. Les clés mélangent `aidp-studio.*` et `aidp.*`. Une classe `Store` existe, mais avec une règle de visibilité qui ne convient pas ici.",
    "Un `createPersistentStore(clé, lecture)` d'une trentaine de lignes. Garder les clés actuelles pour ne perdre aucun réglage.",
    "Une nouvelle préférence s'ajoute en une ligne.",
    "Faible.")
add("S9", "Studio", "L'ancienne liste de l'Inbox est restée après sa réécriture", "basse", "S",
    ["s:pages/inbox/items.tsx:50|DecisionItem", "s:pages/inbox/items.tsx:103|BlockedItem", "s:pages/inbox/items.tsx:143|groupRows", "s:pages/home/HomePage.tsx:75|DecisionRow", "s:components/Gauges.tsx:9|Gauges", "s:api/f1queries.ts:330|useRunFiles"],
    "`groupRows` n'est plus appelé, donc `DecisionItem`, `BlockedItem`, `OtherItem` et `GroupHeading` non plus. L'Accueil a sa propre copie de la même logique d'approbation. D'autres éléments ne servent plus : `Gauges`, `Placeholder`, `useRunFiles`, `useInboxCount`.",
    "Supprimer le code mort, puis extraire un crochet `useGateDecision(decision)` pour l'Accueil et l'Inbox. Déplacer `providersFixture.ts`, utilisé par les seuls tests, dans `test/`.",
    "Environ 100 lignes en moins et une seule logique d'approbation.",
    "Faible.")
add("S10", "Studio", "Petits composants et règles en double", "basse", "S",
    ["s:pages/unity/UnityBuildTab.tsx:28|Kpi", "s:pages/unity/UnityPaletteTab.tsx:16|Kpi", "s:pages/unity/UnityHealthTab.tsx:17|Kpi", "s:pages/issue/IssuePage.tsx:37|ACTIVE_FLOW", "s:pages/board/TicketCard.tsx:26|ACTIVE_FLOW", "s:pages/issue/IssueActions.tsx:13|ACTIVE",
     "s:api/f1queries.ts:375|useProviders", "s:pages/settings/queries.ts:67|useProviders", "s:pages/diff/diffModel.ts:94|buildFileTree"],
    "`Kpi` existe trois fois. La liste des flows actifs est écrite trois fois : un nouvel état oublié dans l'une masque un bouton. Deux `useProviders` partagent la même entrée de cache avec des types et des règles de reprise différents.",
    "`ui/Kpi`, `isActiveFlow()` dans `lib/status.ts`, un seul `useProviders`. Les deux arbres de fichiers peuvent partager leur construction, pas leur affichage.",
    "Un nouvel état de flow se déclare une fois.",
    "Faible.")
add("S11", "Studio", "Des pages trop grosses, avec des blocs répétés à l'intérieur", "moyenne", "M",
    ["s:pages/sessions/SessionPage.tsx:709|FOLLOW_SLACK_PX", "s:components/Sidebar.tsx:391|Sidebar", "s:pages/search/SearchPage.tsx:182|", "s:pages/sessions/SubagentsStatusPanel.tsx:131|", "s:pages/settings/GeneralSection.tsx:42|field"],
    "`SessionPage` fait 1 174 lignes, `Sidebar` 997 dont un composant de 607. `SearchPage` répète ses filtres pour téléphone et bureau, `SubagentsStatusPanel` recopie un bloc de 44 lignes. Les deux formulaires de réglages partagent leur préambule.",
    "Extraire le bloc répété de `SearchPage` et de `SubagentsStatusPanel`. Sortir la zone de saisie de `SessionPage` et les menus de `Sidebar`. À faire après S1 à S3, qui réduisent déjà ces fichiers.",
    "Moins de conflits entre branches et des essais plus ciblés.",
    "Moyen pour `SessionPage`, faible pour le reste.")

# ---------------------------------------------------------------- dépôt
add("D1", "Dépôt", "Des fichiers de travail oubliés à la racine", "basse", "S",
    ["r:deadcode.py:1|", "r:rmarm.py:1|", "r:rustedit.py:1|", "r:gen_brief_539.py:1|", "r:pr_body_592.md:1|", "r:jira_files.txt:1|"],
    "Seize scripts et notes ponctuels, comme `rmitem.py`, `impact.py` ou `RESUME.md`. Un agent peut les prendre pour des outils officiels.",
    "**Décidé le 22 décembre :** vérifier les restes à faire de `p1-followups.md` et `integration-notes.md`, proposer des issues GitHub, puis supprimer les seize fichiers. Garder `env.sh`, `start-daemon.ps1` et `sync-github.sh`.",
    "Une racine lisible, moins de bruit pour les agents.",
    "Aucun : git garde l'historique.")
add("D2", "Dépôt", "AGENTS.md décrit une application qui n'existe plus", "basse", "S",
    ["r:AGENTS.md:13|aidp-desk", "r:AGENTS.md:26|aidp-desk"],
    "Le fichier annonce `src/aidp-desk`, en `egui`. Le dossier réel est `src/aidp-desk-web`, en Tauri. `aidp-launcher` et `aidp-unity` ne sont pas cités. Chaque agent commence avec une carte fausse.",
    "Corriger le tableau en une seule écriture.",
    "Moins de recherches inutiles à chaque session.",
    "Aucun.")
add("D3", "Dépôt", "Les tests Rust se copient plus que le code", "basse", "M",
    ["c:aidp-testkit/git_fixture.rs:142|fn git", "c:aidp-testkit/fake_http.rs:18|RecordedRequest"],
    "3,5 % de lignes dupliquées dans les tests, contre 1,2 % dans le code Rust : 289 blocs, surtout de la mise en place. Je n'ai mesuré que le total, sans lire chaque bloc.",
    "Enrichir `aidp-testkit` au fil des besoins. Pas de chantier dédié.",
    "Des tests plus courts à écrire.",
    "Faible.")
add("D4", "Dépôt", "Rien n'empêche les doublons de revenir", "haute", "S",
    ["w:aidp-studio/eslint.config.js:15|no-restricted-syntax", "w:aidp/crates/aidp-core/tests/repository_source_gates.rs:505|repository_sources_respect_every_gate"],
    "Le dépôt sait déjà imposer des règles : ESLint interdit `setInterval`, et un test Rust vérifie l'architecture. Aucune ne concerne les doublons. Sans garde-fou, des agents qui travaillent en parallèle recréeront un bouton ou un `run_git`.",
    "**Décidé le 22 décembre :** la règle s'active dès la création des composants, avec une liste d'exceptions qui se réduit. Règles prévues : pas de `<button>` ni de `<select>` brut hors de `components/ui`, pas de `navigator.clipboard` hors de `lib/clipboard.ts`, pas de `Command::new` hors du lanceur commun. Ajouter `jscpd` avec un plafond, et une courte liste « où trouver quoi » dans les `AGENTS.md`.",
    "Le gain des autres points dure. C'est le meilleur rapport entre effort et effet.",
    "Faible : une liste d'exceptions qui se réduit au fil des lots.")

FALSE = [
    ("`aidp-fsm`, 14 lignes", "Petite, mais utile : le contrat commun des machines à états, utilisé par flows, tickets et gateway."),
    ("`ItemFailurePolicy`, `HarnessGapPolicy`, `LoopExhaustedPolicy`", "Mêmes valeurs, `Continue` et `Pause`, mais trois décisions distinctes. Les fusionner ferait perdre du sens."),
    ("`DEFAULT_MAX_UTILIZATION` à 0,95 et 0,90", "Deux réglages différents : routage des fournisseurs et automatisations. Seul le nom prête à confusion."),
    ("`\"status\"`, `\"name\"`, `\"type\"` déclarés partout", "Des mots banals dans des contextes sans rapport. Une constante globale créerait un faux lien."),
    ("La version `8.4.7` dans cinq fichiers", "Imposé par Cargo, npm et Tauri. `scripts/release.ps1` est l'outil prévu pour la publication."),
    ("`AgentExecutor` et `FlowExecutorMode`, `BinaryOp` et `CompareOp`", "Ressemblance de valeurs, rôles différents."),
    ("Android et le paquet Unity C#", "Aucun bloc dupliqué trouvé en C# sur 4 758 lignes. Android tient en un fichier Kotlin et reprend le Studio."),
    ("Le launcher et Desk hors du workspace Rust", "Choix assumé, à garder. Une dépendance par chemin vers `aidp-api-types` suffit (C2)."),
]

LOTS = [
    ("Lot 1", "Réparer ce qui est déjà faux", ["E1", "E2", "E3", "E4", "E5", "E6", "E7", "R12", "D2"], "Petites corrections indépendantes. E5 d'abord : c'est le seul risque de perdre un fichier. E7 reçoit un correctif direct, sans attendre R1. E6 demande un essai avec Unity."),
    ("Lot 2", "Kit d'interface du Studio", ["S6", "S1", "S2", "S3", "S4", "S7", "D4"], "Les composants que tu cites : boutons, listes déroulantes, menus. Couleurs d'abord, puis migration page par page."),
    ("Lot 3", "Contrat unique Rust / TypeScript", ["C1", "C2", "S5", "S10", "C3"], "Types générés et un seul client d'API."),
    ("Lot 4", "Socle Rust", ["R9", "R2", "R3", "R10", "R11", "R13"], "Utilitaires, git et processus. À faire avant les fournisseurs, qui s'appuieront dessus."),
    ("Lot 5", "Fournisseurs", ["R1"], "Le plus gros gain en lignes, une fois le socle prêt."),
    ("Lot 6", "Modèles et API du daemon", ["R7", "R8", "R6", "R5", "R4", "R14"], "Le plus délicat : états enregistrés et routage."),
    ("Au fil de l'eau", "Nettoyage", ["S8", "S9", "S11", "R15", "D1", "D3"], "Sans urgence, à glisser entre deux lots."),
]

SEV = {"bug": "Défaut actuel", "haute": "Priorité haute", "moyenne": "Priorité moyenne", "basse": "Priorité basse"}
SIZE = {"S": "Petit", "M": "Moyen", "L": "Grand"}


def check():
    bad = 0
    for p in P:
        for ref in p[5]:
            path, line, symbol = resolve(ref)
            shown = subprocess.run(["git", "show", f"{COMMIT}:{path}"], cwd=ROOT, capture_output=True)
            if shown.returncode:
                print("MISSING", p[0], path); bad += 1; continue
            lines = shown.stdout.decode("utf-8", "replace").splitlines()
            near = "\n".join(lines[max(0, line - 3):line + 2])
            if line > len(lines) or (symbol and symbol not in near):
                hits = [i + 1 for i, t in enumerate(lines) if symbol and symbol in t][:6]
                print("OFF", p[0], f"{path}:{line}", symbol, "->", hits); bad += 1
    ids = [p[0] for p in P]
    planned = [i for lot in LOTS for i in lot[2]]
    if sorted(ids) != sorted(planned):
        print("LOTS mismatch", set(ids) ^ set(planned), [i for i in planned if planned.count(i) > 1]); bad += 1
    return bad


def rich(text):
    out = html.escape(text, quote=False)
    out = re.sub(r"`([^`]+)`", r"<code>\1</code>", out)
    return re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", out)


def card(p):
    pid, zone, title, sev, size, refs, why, how, gain, risk = p
    items = "".join(f"<li>{html.escape(path)}:{line}</li>" for path, line, _ in map(resolve, refs))
    radios = "".join(
        f'<label><input type="radio" name="d-{pid}" value="{v}"><span>{t}</span></label>'
        for v, t in (("oui", "À faire"), ("tard", "Plus tard"), ("non", "Non")))
    return f"""<details class="pt" id="{pid}" data-zone="{html.escape(zone)}" data-sev="{sev}">
<summary><span class="id">{pid}</span><span class="tt">{rich(title)}</span><span class="tag {sev}">{SEV[sev]}</span><span class="meta">{html.escape(zone)}, {SIZE[size].lower()}</span></summary>
<div class="body"><dl><dt>Pourquoi ça pose souci</dt><dd>{rich(why)}</dd><dt>Comment le régler</dt><dd>{rich(how)}</dd><dt>Ce que ça apporte</dt><dd>{rich(gain)}</dd><dt>Risque</dt><dd>{rich(risk)}</dd><dt>Où</dt><dd><ul class="refs">{items}</ul></dd></dl>
<fieldset><legend>Ta décision</legend><div class="radios">{radios}</div><textarea rows="2" aria-label="Commentaire sur {pid}" placeholder="Commentaire"></textarea></fieldset></div></details>"""


CSS = """
:root{--canvas:#16130f;--panel:#1d1913;--card:#25201a;--raised:#2f2921;--line:#3a3328;--strong:#51483a;--ink:#efe6d4;--soft:#d7ccb6;--muted:#b0a48c;--accent:#7bd88f;--on:#0b1a0f;--err:#ff8a7a;--warn:#e8b45a;color-scheme:dark}
@media(prefers-color-scheme:light){:root{--canvas:#f3ecdc;--panel:#faf5e8;--card:#fffdf6;--raised:#e8dfca;--line:#d3c7a8;--strong:#b3a584;--ink:#201a10;--soft:#3d3424;--muted:#5d523d;--accent:#0b6b2f;--on:#fff;--err:#a8321f;--warn:#85560a;color-scheme:light}}
*{box-sizing:border-box}body{margin:0;background:var(--canvas);color:var(--ink);font:15px/1.6 'Instrument Sans',system-ui,sans-serif}
main{max-width:940px;margin:0 auto;padding:36px 20px 110px}h1{font-size:28px;line-height:1.2;margin:0 0 10px}h2{font-size:20px;margin:44px 0 12px}
p{max-width:72ch;margin:0 0 12px;color:var(--soft)}code{font:.88em 'JetBrains Mono',Consolas,monospace;background:var(--raised);padding:1px 4px;border-radius:3px;overflow-wrap:anywhere}
.scroll{overflow-x:auto}table{border-collapse:collapse;width:100%;font-size:14px}th,td{text-align:left;padding:8px 12px 8px 0;border-bottom:1px solid var(--line);vertical-align:top}th{color:var(--muted);font-weight:500}td.n{font-variant-numeric:tabular-nums;white-space:nowrap}
a{color:var(--accent)}.filters{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 14px}
button,select{font:inherit;font-size:14px;color:var(--ink);background:var(--card);border:1px solid var(--strong);border-radius:4px;padding:6px 12px;cursor:pointer}button:hover{background:var(--raised)}button.main{background:var(--accent);color:var(--on);border-color:var(--accent)}
:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
.pt{border:1px solid var(--line);border-radius:6px;background:var(--panel);margin:0 0 8px;scroll-margin-top:12px}.pt[hidden]{display:none}
summary{display:grid;grid-template-columns:38px 1fr auto;gap:2px 12px;padding:12px 14px;cursor:pointer;list-style:none;align-items:baseline}summary::-webkit-details-marker{display:none}summary:hover{background:var(--card)}
.id{font:13px 'JetBrains Mono',Consolas,monospace;color:var(--muted)}.tt{font-weight:600}.meta{grid-column:2;font-size:13px;color:var(--muted)}.tag{font-size:13px;color:var(--muted);white-space:nowrap}.tag.bug{color:var(--err)}.tag.haute{color:var(--warn)}
.pt[data-d=oui] .id{color:var(--accent)}.pt[data-d=non] .tt{text-decoration:line-through;color:var(--muted)}
.body{padding:2px 14px 16px 64px}dl{margin:0}dt{font-size:13px;color:var(--muted);margin-top:12px}dd{margin:2px 0 0;max-width:72ch}.refs{list-style:none;margin:0;padding:0;font:12.5px/1.7 'JetBrains Mono',Consolas,monospace;color:var(--soft);overflow-wrap:anywhere}
fieldset{border:0;border-top:1px solid var(--line);margin:16px 0 0;padding:12px 0 0}legend{font-size:13px;color:var(--muted);float:left;width:100%;margin-bottom:6px}.radios{display:flex;flex-wrap:wrap;gap:6px 18px;clear:both;margin-bottom:8px}label{display:inline-flex;gap:6px;align-items:center;cursor:pointer}input{accent-color:var(--accent)}
textarea{width:100%;font:inherit;font-size:14px;color:var(--ink);background:var(--card);border:1px solid var(--strong);border-radius:4px;padding:8px}
.bar{position:fixed;inset:auto 0 0;background:var(--panel);border-top:1px solid var(--strong);padding:10px 20px;display:flex;flex-wrap:wrap;gap:10px 16px;align-items:center;justify-content:center;font-size:14px}
#out{display:none;margin-top:12px}
@media(max-width:600px){summary{grid-template-columns:34px 1fr}.tag{grid-column:2}.body{padding-left:14px}}
"""

JS = """
const KEY='aidp-audit-duplications';let S={};try{S=JSON.parse(localStorage.getItem(KEY))||{}}catch{}
const pts=[...document.querySelectorAll('.pt')];
const save=()=>{try{localStorage.setItem(KEY,JSON.stringify(S))}catch{}count()};
function count(){const n=pts.filter(p=>S[p.id]?.d).length;document.getElementById('count').textContent=n+' décision'+(n>1?'s':'')+' sur '+pts.length}
for(const p of pts){const s=S[p.id]||{};if(s.d){p.dataset.d=s.d;p.querySelector(`input[value=${s.d}]`).checked=true}
const t=p.querySelector('textarea');t.value=s.c||'';
p.addEventListener('change',e=>{if(e.target.type==='radio'){S[p.id]={...S[p.id],d:e.target.value};p.dataset.d=e.target.value;save()}});
t.addEventListener('input',()=>{S[p.id]={...S[p.id],c:t.value};save()})}
const z=document.getElementById('zone'),v=document.getElementById('sev');
function filter(){for(const p of pts)p.hidden=(z.value&&p.dataset.zone!==z.value)||(v.value&&p.dataset.sev!==v.value)}
z.onchange=v.onchange=filter;
let open=false;document.getElementById('all').onclick=e=>{open=!open;pts.forEach(p=>p.open=open);e.target.textContent=open?'Tout replier':'Tout déplier'};
function go(){const p=document.getElementById(location.hash.slice(1));if(p?.classList.contains('pt')){z.value=v.value='';filter();p.open=true;p.scrollIntoView()}}
addEventListener('hashchange',go);go();
document.getElementById('copy').onclick=async()=>{const L={oui:'À faire',tard:'Plus tard',non:'Non'};
const text='Décisions sur l\\'audit AIDP\\n'+pts.filter(p=>S[p.id]?.d||S[p.id]?.c).map(p=>`${p.id} : ${L[S[p.id].d]||'sans décision'}${S[p.id].c?' ('+S[p.id].c+')':''}`).join('\\n');
const o=document.getElementById('out'),m=document.getElementById('msg');try{await navigator.clipboard.writeText(text);m.textContent='Copié. Colle-le dans la conversation.'}catch{o.style.display='block';o.value=text;o.select();m.textContent='Copie impossible ici : le texte est sélectionné en bas de page.';o.scrollIntoView()}};
count();
"""


def build():
    zones = list(dict.fromkeys(p[1] for p in P))
    bugs = sum(p[3] == "bug" for p in P)
    titles = {p[0]: p[2] for p in P}
    link = lambda i: f'<a href="#{i}" title="{html.escape(titles[i].replace("`", ""))}">{i}</a>'
    lots = "".join(f"<tr><td class='n'>{a}</td><td><strong>{b}</strong><br>{rich(d)}</td><td>{', '.join(map(link, ids))}</td></tr>" for a, b, ids, d in LOTS)
    false = "".join(f"<tr><td>{rich(a)}</td><td>{rich(b)}</td></tr>" for a, b in FALSE)
    zopts = "".join(f"<option>{html.escape(z)}</option>" for z in zones)
    sopts = "".join(f'<option value="{k}">{t}</option>' for k, t in SEV.items())
    doc = f"""<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Audit des duplications AIDP</title><style>{CSS}</style></head><body><main>
<h1>Audit des duplications AIDP</h1>
<p>Le copier-coller pur est rare : 1,2 % des lignes en Rust, 1,1 % dans le Studio. Le vrai problème est ailleurs : la même idée est réécrite à plusieurs endroits, avec de petites différences. {bugs} de ces différences sont déjà des défauts, visibles ou probables.</p>
<p>Trois chantiers concentrent l'essentiel du gain : un kit de composants pour le Studio ({link("S1")}, {link("S2")}, {link("S3")}), des types générés depuis Rust ({link("C1")}) et un socle commun pour les trois fournisseurs copiés ({link("R1")}). Le point {link("D4")} empêche les doublons de revenir.</p>
<p>Ouvre un point, choisis, commente, puis copie tes décisions avec le bouton du bas.</p>
<h2>Ordre proposé</h2><div class="scroll"><table><thead><tr><th>Lot</th><th>Contenu</th><th>Points</th></tr></thead><tbody>{lots}</tbody></table></div>
<h2>Les {len(P)} points</h2>
<p>Taille : « petit » touche quelques fichiers, « moyen » une crate ou une famille d'écrans, « grand » se découpe en plusieurs PR.</p>
<div class="filters"><select id="zone" aria-label="Zone"><option value="">Toutes les zones</option>{zopts}</select><select id="sev" aria-label="Priorité"><option value="">Toutes les priorités</option>{sopts}</select><button type="button" id="all">Tout déplier</button></div>
{''.join(map(card, P))}
<h2>Ressemblances à ne pas fusionner</h2><p>Les outils les signalent, mais les réunir compliquerait le code.</p><div class="scroll"><table><tbody>{false}</tbody></table></div>
<h2>Méthode et limites</h2>
<p>Code analysé au commit <code>0d79334e</code>. Graphify a été mis à jour (48 338 nœuds). J'ai ajouté <code>jscpd</code> pour les blocs copiés, et un index syntaxique de 7 530 fonctions, 408 enums et 6 142 constantes Rust, ainsi que des fonctions, types et balises du Studio. J'ai ensuite lu le code des cas retenus. Le générateur du rapport a vérifié que chaque référence existe.</p>
<p><strong>État au 23 décembre : tous les lots sont codés.</strong> PR #265 à #288 fusionnées pour les lots 1 à 6 et le nettoyage du Studio ; #289 (code Rust mort) et la PR des garde-fous de D4 suivent. D1 : les seize fichiers ne sont plus dans le dépôt. D3 n'est pas un chantier : <code>aidp-testkit</code> s'enrichit au fil des besoins.</p><p><strong>Volontairement laissé :</strong> <code>gh.rs</code> et <code>worktrees.rs</code> gardent leurs appels directs (R2) ; <code>apply_agent_event</code> n'est pas découpé (R14) ; les menus de <code>Sidebar</code> étaient déjà sortis, son composant principal reste long (S11) ; les fonctions Rust utilisées seulement par des tests restent (R15). La notification « CI terminée » du Studio ne se déclenche jamais, car <code>handle_github</code> n'est branché nulle part : à décider.</p><p>Duplication mesurée par <code>jscpd</code> sur le code de production, blocs de 8 lignes et 70 mots au moins : 0,49 %. La CI refuse plus de 0,6 %.</p>
<p>Je n'ai lancé ni l'application ni les tests : les défauts viennent de la lecture du code. Je n'ai pas lu chaque ligne du dépôt, donc une duplication écrite très différemment peut m'avoir échappé. Le dossier <code>skill/</code> (modèles de pipelines) et les fichiers JavaScript n'ont pas été audités. Les gains en lignes sont des estimations.</p>
<textarea id="out" rows="8" readonly aria-label="Décisions à copier"></textarea>
</main><div class="bar"><span id="count"></span><button type="button" class="main" id="copy">Copier mes décisions</button><span id="msg" role="status"></span></div><script>{JS}</script></body></html>"""
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(doc, encoding="utf-8")
    print("written", OUT, len(doc), "points", len(P), "bugs", bugs)


bad = check()
print("bad refs", bad)
if not bad or "--force" in sys.argv:
    build()
