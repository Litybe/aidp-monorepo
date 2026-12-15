# Intégration Hermes Agent

Faire tourner les stages AIDP sur Hermes Agent (`runner: hermes`) avec un profil Hermes par rôle, des garde-fous équivalents aux règles autonomes AIDP, des skills partagées entre profils et un apprentissage automatique en fin de flow. AIDP reste l'orchestrateur : rien ici ne remplace le FlowEngine, les gates, les scopes ou le Vault.

| Fichier | Rôle |
|---|---|
| `aidp_guard.py` | Hook Hermes `pre_tool_call` : règles autonomes + lecture seule par profil/stage |
| `aidp_flow_learn.py` | Rétrospective Hermes en fin de flow, patch des skills partagées |
| `examples/hermes-profiles.example.yaml` | Délégation `profile_routes` (default) et `model_map` (workers), hook |
| `examples/aidp-config.hermes.example.json` | Providers `hermes-*` et règles de routage de `~/.aidp/config.json` |
| `examples/automation.hermes-learn.json` | Automation gateway `flow.ended` → `aidp_flow_learn.py` (Windows) |
| `examples/automation.hermes-learn.linux.json` | La même automation sur Linux (VPS) |
| `test_aidp_guard.py`, `test_aidp_flow_learn.py` | `python skill/hermes/test_<x>.py` |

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

Actif pour les profils `aidp-*` ou tout process avec `AIDP_RUN` ; `default` passe sans contrôle.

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
4. Routes essayées dans l'ordre jusqu'à une réponse JSON finale valide : `freellm:auto:smart`, `nous:upstage/solar-mini-4-5:free`, `anthropic:claude-sonnet-5-5` (`AIDP_LEARN_ROUTES` pour changer).
5. Rapport `<vault>/Reports/hermes-learn/<KEY>-<flow>-<date>.md`, journal `_ledger.jsonl` (route, statut, durée). Un verrou sérialise les apprentissages.

Installation : `aidp gateway automations add skill/hermes/examples/automation.hermes-learn.json`, puis `aidp gateway automations list`. Rattrapage d'un ticket : `python skill/hermes/aidp_flow_learn.py --key GH-123 --flow game-code --status done` (`--dry-run` affiche le prompt).

Le repli de route ne juge pas la qualité : une règle médiocre rendue proprement par le modèle gratuit est gardée. Relire les rapports du Vault ; annuler via l'historique du curator ou une sauvegarde de `skills/`.

Autres variables : `AIDP_LEARN_PROFILE` (`aidp-ro`), `AIDP_LEARN_REASONING` (`medium`), `AIDP_LEARN_MAX_TURNS` (`40`), `AIDP_LEARN_RUN_BUDGET` (`1200` s), `AIDP_LEARN_SKIP_FLOWS` (`flow-doctor`), `AIDP_HERMES_BIN`.

## Linux (VPS)

Sur un VPS Linux (`src/aidp/scripts/vps/README.md`), seuls les chemins changent :

- `HERMES_HOME` vaut `~/.hermes` par défaut. `aidp_flow_learn.py` y met son verrou (`cache/`) et `aidp_guard.py` autorise l'écriture dans `~/.hermes/cache`.
- Le garde-fou lit ses racines dans `~/.aidp/aidp.env` (chargé par `~/.bashrc` et par le service `aidp-gateway`), par exemple :

  ```sh
  AIDP_GUARD_VAULT=/home/<user>/AIDP/Vault
  AIDP_GUARD_WORKTREE_ROOT=/home/<user>/wt
  AIDP_GUARD_EDITOR_ROOT=/home/<user>/projects/<jeu>
  ```

- Dans les profils Hermes, le hook pointe vers le clone Linux : `command: /home/<user>/AIDP/skill/hermes/aidp_guard.py` (et non `D:/AIDP/...`). Le script doit être exécutable (`chmod +x`).
- Skills partagées : un lien symbolique remplace la jonction Windows.

  ```sh
  h="${HERMES_HOME:-$HOME/.hermes}"
  for p in aidp-ro aidp-worktree aidp-editor aidp-art; do
    mv "$h/profiles/$p/skills" "$h/profiles/$p/skills.bak-pre-link"
    ln -s "$h/skills" "$h/profiles/$p/skills"
    hermes -p "$p" config set curator.enabled false
  done
  ```

- Automation de fin de flow : `aidp gateway automations add skill/hermes/examples/automation.hermes-learn.linux.json`, après avoir remplacé `/home/aidp` par le dossier personnel.
- Le profil `aidp-editor` parle à l'éditeur ouvert sur l'écran virtuel `:99` (service `unity-editor`). Les scénarios PlayMode ne se jouent pas sur le VPS : le flow `game-test-code` se lance depuis le PC.
- Tests des scripts sous Linux : `python3 skill/hermes/test_aidp_guard.py` et `python3 skill/hermes/test_aidp_flow_learn.py`.
