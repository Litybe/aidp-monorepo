# Intégration Hermes Agent

Faire tourner les stages AIDP sur Hermes Agent (`runner: hermes`) avec un profil Hermes par rôle, des garde-fous équivalents aux règles autonomes AIDP, des skills partagées entre profils et un apprentissage automatique en fin de flow. AIDP reste l'orchestrateur : rien ici ne remplace le FlowEngine, les gates, les scopes ou le Vault.

| Fichier | Rôle |
|---|---|
| `aidp_guard.py` | Hook Hermes `pre_tool_call` : règles autonomes + lecture seule par profil/stage |
| `aidp_flow_learn.py` | Rétrospective Hermes en fin de flow, patch des skills partagées |
| `model_bump.py` | Suivi des nouveaux modèles Claude/Gemini (diff, test, rewrite Hermes + AIDP + prix) |
| `examples/hermes-profiles.example.yaml` | Délégation `profile_routes` (default) et `model_map` (workers), hook |
| `examples/aidp-config.hermes.example.json` | Providers `hermes-*` et règles de routage de `~/.aidp/config.json` |
| `examples/automation.hermes-learn.json` | Automation gateway `flow.ended` → `aidp_flow_learn.py` |
| `test_aidp_guard.py`, `test_aidp_flow_learn.py`, `test_model_bump.py` | `python skill/hermes/test_<x>.py` |

## Profils

| Profil | Stages | MCP | Écriture |
|---|---|---|---|
| `aidp-ro` | prepare, plan, review, verdict, diagnose, knowledge, scan_* | `aidp-rag` | Vault seulement |
| `aidp-worktree` | implement, fix, write, map/doc/audio en `W:/wt/<ticket>` | `aidp-rag` | worktree, jamais `W:/PixelHood` |
| `aidp-editor` | test, import, playtest sur l'Éditeur ouvert | `aidp-rag`, `unity-mcp` | checkout principal |
| `aidp-art` | brief, generate, animate, verify (pixel art) | `aidp-rag`, `aseprite`, `pixellab` | lecture seule en brief/verify/review |

Création (logins partagés avec `default`, pas d'alias PATH) :

```sh
for p in aidp-ro aidp-worktree aidp-editor aidp-art; do
  hermes profile create $p --clone --sync-imports --no-alias --description "..."
done
```

Puis, par profil : `model`, `mcp_servers` filtrés, bloc `delegation` (`model_map`) et `hooks` d'après `examples/hermes-profiles.example.yaml`. Côté AIDP, une entrée provider par profil (`args: ["--profile=<p>", "--provider", "<x>"]`, `unenforced_rules: "allow"`) et les règles de `examples/aidp-config.hermes.example.json`. Vérifier : `aidp agents route --kind stage --template unity-review --stage review --role unity-pr-reviewer --model medium`.

`unenforced_rules: "allow"` est requis : `aidp-provider-hermes` lance toujours `--yolo` et refuse un `AgentSpec` portant `allowed_tools` / `denied_*` que la CLI n'applique pas. Ces règles sont tenues par `aidp_guard.py` et le filtrage MCP par profil.

## Garde-fou `aidp_guard.py`

Actif pour les profils `aidp-*` et pour toute session qu'AIDP mène sans l'utilisateur : stage de workflow, session autonome, tâche de fond (`--source tool`), et leurs sous-agents. Une conversation avec l'utilisateur passe sans contrôle, `gh pr merge` compris.

La session se reconnaît à son premier message dans `state.db`, pas à `AIDP_RUN` : toutes les sessions partagent une gateway Hermes, et le hook hérite de l'environnement du stage qui l'a démarrée. `AIDP_RUN` ne sert que si la session est illisible.

- Toujours : pas de `git push --force` / `-f` / `+refspec`, pas de push vers `main`/`master`, pas de `gh pr merge|close`, pas d'écriture dans `~/.aidp`, `.env*`, `auth.json`, pas d'écriture dans le checkout Éditeur depuis un worktree.
- Lecture seule (`aidp-ro`, `AIDP_READ_ONLY=1`, ou `aidp-art` avec `AIDP_STAGE` ∈ review/verify/brief/prepare/verdict/report/diagnose/plan) : écriture limitée au Vault, `AIDP_STAGE_DIR` et dossiers temporaires ; `git`/`gh` mutants, `sed -i`, écriture via `execute_code` et MCP mutants (Aseprite hors inspection, Pixellab hors `get_*`/`list_*`, Unity) bloqués.
- Chemins : `AIDP_GUARD_VAULT` (défaut `D:/AIDP/Vault`), `AIDP_GUARD_WORKTREE_ROOT` (`W:/wt`), `AIDP_GUARD_EDITOR_ROOT` (`W:/PixelHood`).
- Le hook ne filtre pas `skill_manage` ni `memory` : ils écrivent dans le profil Hermes, pas dans un dépôt.
- `hermes hooks doctor` par profil ; une modification du script exige une nouvelle approbation (automatique avec `hooks_auto_accept: true`).

## Skills partagées

Chaque profil Hermes a son propre `skills/`. Pour qu'un apprentissage serve à tous, `profiles/<p>/skills` est une jonction vers `skills/` du profil `default` (Windows, sans droits admin) :

```powershell
$h = "$env:LOCALAPPDATA\hermes"
foreach ($p in "aidp-ro","aidp-worktree","aidp-editor","aidp-art") {
  Rename-Item "$h\profiles\$p\skills" "skills.bak-pre-junction"
  New-Item -ItemType Junction -Path "$h\profiles\$p\skills" -Target "$h\skills"
  hermes -p $p config set curator.enabled false
}
```

Le curator ne tourne que sur `default` (un seul passage sur le dossier commun). `mklink /J` lancé via `cmd //c` depuis git-bash ne crée pas la jonction : passer par PowerShell et vérifier `(Get-Item ...).LinkType -eq 'Junction'`.

## Apprentissage en fin de flow

Un stage AIDP est un seul tour Hermes `--oneshot` : la revue automatique des skills ne se déclenche qu'après `skills.creation_nudge_interval` itérations d'outils et tourne en thread daemon que la sortie du processus peut couper. `aidp_flow_learn.py` fait donc l'apprentissage une fois, à la fin du flow :

1. Automation gateway `flow.ended` (action `command`, sans shell ; contexte dans `AIDP_AUTOMATION_CONTEXT`). Ignore `aborted` / `cancelled` et `flow-doctor`.
2. Indexe `<vault>/Pipelines/<projet>/<KEY>/<run>/<stage>/` (findings, verdicts, result.json, rapports, plans).
3. Une session `hermes chat --oneshot --profile=aidp-ro` : au plus 3 leçons réutilisables, de préférence en `skill_manage patch` d'une skill existante ; aucune modification si rien n'est généralisable.
4. Routes essayées dans l'ordre jusqu'à une réponse JSON finale valide : `freellm:auto:smart`, `nous:upstage/solar-mini-4-5:free`, `anthropic:claude-sonnet-5-6` (`AIDP_LEARN_ROUTES` pour changer).
5. Rapport `<vault>/Reports/hermes-learn/<KEY>-<flow>-<date>.md`, journal `_ledger.jsonl` (route, statut, durée). Un verrou sérialise les apprentissages.

Installation : `aidp gateway automations add skill/hermes/examples/automation.hermes-learn.json`, puis `aidp gateway automations list`. Rattrapage d'un ticket : `python skill/hermes/aidp_flow_learn.py --key GH-123 --flow game-code --status done` (`--dry-run` affiche le prompt).

Le repli de route ne juge pas la qualité : une règle médiocre rendue proprement par le modèle gratuit est gardée. Relire les rapports du Vault ; annuler via l'historique du curator ou une sauvegarde de `skills/`.

Autres variables : `AIDP_LEARN_PROFILE` (`aidp-ro`), `AIDP_LEARN_REASONING` (`medium`), `AIDP_LEARN_MAX_TURNS` (`40`), `AIDP_LEARN_RUN_BUDGET` (`1200` s), `AIDP_LEARN_SKIP_FLOWS` (`flow-doctor`), `AIDP_HERMES_BIN`.

## Suivi des modèles `model_bump.py`

Détecte les nouveaux modèles Claude (`models_dev_cache.json` `anthropic`, familles lues depuis le champ `family` du cache avec repli sur `claude-<famille>-<maj>[-<min>]`) et Gemini (`D:/DevTools/agy/agy models` + dates `google`). Les noms de code Gemini (`helium`, `neon`, ...) n'ont pas d'ordre : seul un numéro de version supérieur sur la même série est proposé automatiquement ; tout nouveau nom de code est signalé une fois (`nouveau, à choisir avec --map`).

- `python skill/hermes/model_bump.py check` : met à jour `~/.aidp/model-prices.json` (et pose `AIDP_MODEL_PRICES` si absente) depuis les modèles Claude/Gemini du cache ayant `cost.input`/`cost.output`, sans toucher `config.yaml` ni `~/.aidp/config.json`, puis affiche le diff (ancien → nouveau, cibles, prix in/out). Stdout vide si rien de nouveau (mode cron silencieux).
- `python skill/hermes/model_bump.py apply [--map ancien=nouveau]` : teste chaque nouveau modèle via `hermes chat --oneshot`, sauvegarde, met à jour `config.yaml` (via `hermes config set`), `~/.aidp/config.json` (pour `hermes-agy` : IDs confirmés par `agy models`) et `~/.aidp/model-prices.json` (plus `AIDP_MODEL_PRICES` si absente).
- `python skill/hermes/model_bump.py install` : copie dans `%LOCALAPPDATA%/hermes/scripts/` et crée le cron quotidien `--no-agent` (idempotent).
- `python skill/hermes/model_bump.py init-prices` : initialise `~/.aidp/model-prices.json` depuis l'asset et pose `AIDP_MODEL_PRICES`.
