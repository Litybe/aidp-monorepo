# Comment fonctionnent les workflows AIDP ?

Référence complète du moteur : [flows.md](../src/aidp/docs/flows.md) ; des tickets et du dispatcher :
[tickets.md](../src/aidp/docs/tickets.md) ; des flows actifs : [skill/templates/flows/README.md](../skill/templates/flows/README.md).
Un flow en échec : [flow-recovery.md](flow-recovery.md).

## Quelle différence entre pipeline, flow, workflow, run, stage et ticket ?

| Terme | Sens |
|---|---|
| Ticket | L'unité de travail : miroir d'une issue GitHub (`GH-<n>`) ou ticket local (`LOC-<n>`). |
| Pipeline | Template YAML sous `skill/templates/`, fait de `stages:`, exécuté par des agents. Lancé par `aidp run` ou par une étape de flow. |
| Stage | Une étape d'un pipeline. |
| Flow | Définition sous `skill/templates/flows/` : la suite d'étapes (`steps:`) d'un ticket, exécutée par le daemon. Ce n'est pas un pipeline et elle ne se lance pas avec `aidp run`. |
| Step | Une étape d'un flow : `action` (sans IA), `pipeline`, `wait`, `human` ou `loop`. |
| Run | Une exécution. Un run de flow (`aidp flow list`) enchaîne des runs de pipeline ; un seul run de flow actif par ticket. |
| Workflow | Deux sens : un workflow GitHub Actions (`unity-tests.yml`, joué par l'action `gh.workflow_run`) ; `engine: "workflow"`, l'ancien chemin où une session Claude pilote le pipeline, au lieu du run natif par défaut. |

## Comment un ticket va-t-il de l'issue au merge ?

1. La synchro GitHub (`github.sync_minutes`, ou `aidp ticket sync --source github`) crée `GH-<n>` et le route avec `routing.yaml`.
2. L'issue attend `aidp:ready` (`ready_required`). Sans critère `CA-n` ou sans règle de routage : `aidp:triage`.
3. Le dispatcher démarre le `flow:` de la route (voie de développement, ou voie des bugs).
4. Code, art et map : le flow DEV produit la PR et finit sur `aidp:to-test` ; le dispatcher démarre ensuite le `test_flow:`.
5. Doc, audio et bugs : un seul flow va jusqu'au merge.
6. Une personne valide le merge (étape `merge_approval`), sauf les exceptions ci-dessous.

```mermaid
flowchart TD
  I[Issue GitHub] --> S[synchro + routing.yaml]
  S -->|aucune règle ou pas de CA-n| T[aidp:triage]
  S -->|aidp:ready| D{route}
  D -->|code, art, map| DEV[claim, worktree, branch, implement, to_test, clean]
  DEV -->|aidp:to-test| TEST[worktree, branch, test_label, verify_loop]
  D -->|doc, audio| DOC[claim, worktree, branch, implement, checks]
  D -->|bug| BUG[claim, worktree, branch fix, implement, ci, checks]
  TEST --> M[ready, await]
  DOC --> M
  BUG --> M
  M --> A[merge_approval]
  A --> L[merge_loop, avec merge-conflict si conflit]
  L -->|mergé| F[done, clean]
  L -->|non mergé| B[aidp:blocked]
```

## Que fait chaque flow actif ?

| Flow | Étapes propres |
|---|---|
| `game-full-goal`, `game-art-goal`, `game-map-goal` | DEV : `unity-implement-goal`, `art-produce-goal`, `map-produce-goal`. La revue est faite par un sous-agent dans la même session. Pas de merge. |
| `game-test-code-goal`, `game-test-art-goal`, `game-test-map-goal` | TEST en worktree. `verify_loop` : 3 passes, 2 corrections au plus ; CI `unity-tests.yml`, `pr.checks`, puis `unity-test-and-fix-goal`, `art-test-goal` ou `map-test-goal`. Rouge après la passe 3 : `aidp:blocked`. |
| `game-doc-goal`, `game-audio-goal` | Pas de voie de test : `doc-write-goal` ou `audio-produce-goal`, puis checks de la PR. |
| `game-bug-code-goal`, `game-bug-art-goal`, `game-bug-map-goal` | Branche `fix/`, CI Unity si le ticket a une branche parente, checks, merge, fermeture de l'issue. |
| `dependabot-auto` | Hors jeu : vérification, rebase si conflit, squash d'un patch ou mineur vert. Sinon `aidp:blocked`. |

## Quand le merge se fait-il sans validation humaine ?

Seulement dans `game-bug-code-goal` : le pipeline `merge-review-lite-helium` relit la PR. `merge_approval` est sauté si la
politique d'approbation du dépôt l'autorise ([approvals.md](../src/aidp/docs/approvals.md)), ou si la PR vise une branche
parente et que la revue dit `done`. `dependabot-auto` merge aussi seul. Tous les autres flows ont une étape `merge_approval`.

## Quel flow pour quel type d'issue ?

Le `test_flow` d'une règle n'est démarré que si le ticket passe en `aidp:to-test`. Les flows de bug vont jusqu'au merge
sans ce label : le `test_flow` affiché sur leurs lignes ne sert que si on le pose à la main.

Les règles sont dans `routing.yaml`, dans le dossier d'état du daemon (`D:\AIDP\gateway\routing.yaml`). La première règle qui
correspond gagne ; le fichier est relu quand il change. Table PixelHood au 2026-12-29 :

| Ordre | Label de l'issue | `flow` | `test_flow` |
|---|---|---|---|
| 1 | `bug:art` | `game-bug-art-goal` | aucun |
| 2 | `bug:map` | `game-bug-map-goal` | aucun |
| 3 | `bug:code`, `bug` | `game-bug-code-goal` | `game-test-code-goal` |
| 4 | `pixelart`, `art`, `sprite`, `pixel:*`, `asset:*` | `game-art-goal` | `game-test-art-goal` |
| 5 | `map`, `ldtk`, `level`, `salle` | `game-map-goal` | `game-test-map-goal` |
| 6 | `doc`, `bible`, `documentation` | `game-doc-goal` | aucun |
| 7 | `audio`, `sfx`, `music` | `game-audio-goal` | aucun |
| 8 | `dev`, `code`, `feature`, `enhancement`, `tech` | `game-full-goal` | `game-test-code-goal` |

Sans label de route, les mots entiers du titre et du corps décident, dans cet ordre :

| Mots | Route |
|---|---|
| `bug`, `crash`, `régression`, `regression` | bug code |
| `sprite`, `pixelart`, `animation`, `tileset`, `palette`, `icône`, `icone` | art |
| `map`, `ldtk`, `salle`, `niveau`, `room`, `level` | map |
| `bible`, `documentation`, `lore`, `dialogue` | doc |
| `script`, `controller`, `système`, `systeme`, `shader`, `ui` | code |

Aucune règle : ticket `unrouted`, `blocked: needs-routing`. Après correction : `aidp ticket route --from-unrouted`.

## Que se passe-t-il quand aucun nom de flow n'est donné ?

Il n'y a plus de flow par défaut (`perso-delivery` est supprimé). `aidp flow start <KEY>` sans `--flow` est refusé, et avec
`dispatcher.launch: flow`, un ticket sans flow de route est ignoré avec la raison `no-flow`. Un ticket dont la route
déclare `flow:` démarre ce flow.
