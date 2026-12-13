# Pipelines de contenu gamedev : art, map, audio, doc

Templates `version: 5` (lite `*-lite-*` en production ; anciens multi-stages archivés dans `skill/templates/legacy/`, non chargés), joués par `aidp` et appelés par les flows `game-art-lite`, `game-map-lite`, `game-audio-lite`, `game-doc-lite`, `game-bug-art-lite`, `game-bug-map-lite` et les flows de test (`game-test-art-lite`, `game-test-map-lite`). Les pipelines `unity-*-lite-*` et `issue-refine` sont décrits ailleurs ; le contrat du compile gate C1 et des scénarios C2 est dans `unity-verify.md` (skill `unity-issue-workflow`).

| Route | Produire | Revue / Correction | Test |
|---|---|---|---|
| `art` | `art-produce-lite-hydrogen` | `art-review-fix-lite-sonnet` | `art-headless-lite-hydrogen` |
| `map` | `map-produce-lite-hydrogen` | `map-review-fix-lite-sonnet` | `map-headless-lite-hydrogen` |
| `audio` | `audio-produce-lite-hydrogen` | `audio-review-fix-lite-sonnet` | aucun |
| `doc` | `doc-write-lite-sonnet` | `doc-review-fix-lite-hydrogen` | aucun (pas d'éditeur Unity) |

## Sorties lues par les flows (contrats C4 et C9)

Le dernier stage de chaque pipeline écrit `result.json` (objet plat, champs C4) et recopie ces
valeurs dans les `signals` de son enveloppe. Le daemon expose chaque clé de `result.json` comme
`steps.<id>.outputs.<clé>`, en plus des fichiers déjà exposés (`pr.json`, `verdict.json`,
`findings.json`, `review.md`, `report.md`). Statut `blocked` : raison dans `signals.blocked_reason`.

| Pipeline | Stage | `result.json` (champs) |
|---|---|---|
| `art-produce-lite-hydrogen`, `map-produce-lite-hydrogen`, `audio-produce-lite-hydrogen`, `doc-write-lite-sonnet` | `executor` | `pr` (numéro), `branch`, `summary` |
| `*-review-fix-lite-*` | `executor` | `verdict` (`clean`, `fixed` ou `blocked`), `pr`, `branch`, `pushed`, `findings`, `fixed`, `open`, `summary` |
| `art-headless-lite-hydrogen`, `map-headless-lite-hydrogen` | `executor` | `passed` (booléen), `report` (+ `pr`, `failed`, `deferred`, `blocked`, et `rooms` pour `map-headless`) |
| `art-meta` | `meta` | `created`, `pushed`, `errors`, `skipped` |

Fichiers conservés : `pr.json` (`pr`, `branch`, `summary`, `url`, …), `review-fix.json`, `test.json`, `meta.json`, `report.md`. Collision de clé : `steps.<id>.outputs.pr` est le numéro de `result.json`, le fichier `pr.json` passe sous `pr_file`.

Chaque pipeline lite n'a qu'un seul stage (`executor`, ou `meta` pour `art-meta`) qui délègue le travail borné (lecture, inspection, vérifications mécaniques) à des sous-agents. Correspondance réelle `provider` / `model` : Hydrogen = `hermes-agy` (`model: medium`, `effort: medium`), Sonnet = `hermes-claude` (`model: medium`, `effort: medium`), Haiku = `hermes-claude` (`model: low`, `effort: low`). Les anciens pipelines multi-stages (`prepare`, `brief`, `generate`, `animate`, `graph`, `rooms`, `plan`, `fix`, `report`, etc.) sont archivés dans `skill/templates/legacy/` (non chargés).

## art-produce-lite-hydrogen (legacy : `skill/templates/legacy/art-produce.yaml`)

Stage unique `executor` (agent `pixel-artist`, `provider: hermes-agy`, `model: medium`, `effort: medium`, skills `pixellab-pip`, `pixel-art`, `pixel-palette`, `pixel-character`, `pixel-animation`, `pixel-tileset`).

- `PHASE 1 (prepare)` : inspecte le repo (`gh repo view`), l'issue (`gh issue view`) et `base_branch` (sinon branche par défaut) ; garde la branche courante si différente de la base, sinon crée `art/<issue>-<slug>` ; extrait les critères `CA-n`, les références (`source`, `style_refs`, `existing_sprites`) et les tables `## Pixellab` / `Animation` / VFX.
- `PHASE 2 (brief)` : fixe la direction artistique : `view`, `size` (depuis `mcp__aseprite__project_profile` si vide), rampes de `palette`, silhouette, point focal, plan d'animation (ms/frame) et plan Pixellab chiffré dans `max_cost`.
- `PHASE 3 (generate & animate)` : charge `pixellab-pip`, vérifie `get_balance`, génère la base statique en Pixellab v3 depuis les images de référence (`get_upload_url`, `create_character` / outils v3, jamais `skeleton-v3` ni `pixminimax`), verrouille la palette (`reduce_colors` + `save_to_asset`), copie le rendu dans `pixellab.png`, importe dans `.aseprite` (calque `body`, palette `.gpl`). Si `asset_kind` finit par `_animation`, anime via Pixellab v3 (`animate_character` / `animate_object` / `animate_image`) puis finalise dans Aseprite (tags, timings ms, holds, ancre, anti-boil, boucle, export sheet/PNG/JSON). Trace tous les appels dans `pixellab-usage.json` (C6).
- `PHASE 4 (report & PR)` : commit des seuls fichiers d'asset (`.aseprite`, sheet/PNG/JSON, aperçus ; aucun `.meta` en worktree), push, ouvre/met à jour la PR draft (`gh pr create --draft`, `Closes #<issue>`), écrit `pr.json`, `result.json` (`pr`, `branch`, `summary`) et `knowledge-proposals.json`.
- Entrées : `issue`, `prompt`, `asset_kind` (défaut `character`), `source`, `style_ref`, `view` (défaut `side`), `size`, `palette` (défaut `rosy-42`), `max_cost` (défaut **15**, réserve de 5 pour review-fix si possible), `base_branch`, `feature`.
- Sorties (`outputs`) : `pr.json`, `result.json`, `pixellab-usage.json`, `knowledge-proposals.json`.

## art-review-fix-lite-sonnet (legacy : `skill/templates/legacy/art-review.yaml`, `art-fix.yaml`)

Stage unique `executor` (agent `pixel-reviewer`, `provider: hermes-claude`, `model: medium`, `effort: medium`, skills `pixellab-pip`, `pixel-review`, `pixel-art`, `pixel-palette`, `pixel-animation`, `pixel-character`, `pixel-tileset`).

- `SETUP` : localise la PR (`pr`, sinon liée à `issue`, sinon PR ouverte de la branche), vérifie l'arbre propre (ignore `*.meta` et fichiers Unity Editor non suivis), `gh pr checkout <pr>`.
- `fix_from: review` (défaut) :
  - `PHASE 1 (review)` : lit critères et BIBLE, mesure les assets via Aseprite MCP (`sprite_inspect`, `tag_list`, `lint` avec `palette`, `anim_audit`, `unity_validate`), classe en `bloquant` vs `mineur` (import Unity / `.meta` reportés, jamais bloquants), inclut fils non résolus et commentaires humains.
  - `PHASE 2 (fix)` : si aucun bloquant, saute phases 2 et 3 (`verdict: clean`, aucun commit/push). Sinon copie le PNG en `baseline.png`, applique la plus petite retouche Aseprite/Pixellab (pas de redessin à la main), vérifie `scripts/pixellab_fidelity.py --base baseline.png --final <png>`. Les mineurs sont listés sans être corrigés.
  - `PHASE 3 (verify & publish)` : re-mesure Aseprite MCP, commit (`fix(art): ...`, sans `.meta`), push sur la branche de PR, répond/résout les fils corrigés, poste `art-fix-summary` et le commentaire de revue (`review.md`). Verdict `clean`, `fixed` ou `blocked`.
- `fix_from: test` : lit uniquement les lignes en échec du dernier rapport `art-headless` (`test.json` / `report.md` / commentaire), fils non résolus et checks PR rouges (`gh pr checks`), corrige les défauts d'asset bloquants (jamais `.meta` ni scènes), `pixellab_fidelity.py`, commit, push, poste `art-fix-summary`. Verdict `fixed` ou `blocked` (jamais `clean`).
- Entrées : `issue`, `pr`, `fix_from` (`review`|`test`), `palette` (`rosy-42`), `base_branch`, `max_cost` (15), `feature`.
- Sorties (`outputs`) : `review-fix.json`, `result.json` (`verdict`, `pr`, `branch`, `pushed`, `findings`, `fixed`, `open`, `summary`), `pixellab-usage.json`, `knowledge-proposals.json`.

## art-headless-lite-hydrogen et art-meta (legacy : `skill/templates/legacy/art-import.yaml`)

- `art-headless-lite-hydrogen` : stage unique `executor` (agent `executor`, `provider: hermes-agy`, `model: medium`, `effort: medium`, skills `pixel-review`, `pixel-animation`, `pixel-palette`). Exécuté en worktree sans éditeur Unity ni Unity MCP.
  - `PHASE 1 (prepare)` : vérifie `Assets/`, localise la PR, `git fetch` + `git merge --ff-only` (sinon `blocked: branch-diverged`), lit `CA-n`, liste `deferred` de la dernière revue, `.png`/`.aseprite` et rendus Pixellab.
  - `PHASE 2 (test & meta)` : vérifie `.png`/`.aseprite` et mesures Aseprite MCP (`sprite_inspect`, `tag_list`, `lint`, `unity_validate`, `palette_get`), `scripts/pixellab_fidelity.py` (exit 1 = `minor`), puis `scripts/unity_meta.py --repo . --base origin/<base>` (`meta.json`) ; commit et push par nom des seuls `.meta` créés (`chore(art): .meta générés sans éditeur`). Critères Unity-only marqués `deferred`.
  - `PHASE 3 (report)` : écrit `test.json`, `report.md`, `result.json` (`passed`, `pr`, `failed`, `deferred`, `report`, `blocked`), `knowledge-proposals.json`.
  - Entrées : `issue`, `pr`, `feature`. Sorties (`outputs`) : `test.json`, `meta.json`, `report.md`, `result.json`, `knowledge-proposals.json`.
- `art-meta` : stage unique `meta` (agent `executor`, `provider: hermes-claude`, `model: low`, `effort: low`), appelé dans `game-art-lite` et `game-bug-art-lite` pour créer et pousser les `.meta` manquants via `scripts/unity_meta.py` sans test ni revue. Entrées : `issue`, `pr`, `base_branch`, `feature`. Sorties (`outputs`) : `result.json` (`created`, `pushed`, `errors`, `skipped`), `meta.json`.

## map-produce-lite-hydrogen (legacy : `skill/templates/legacy/map-produce.yaml`)

Stage unique `executor` (agent `executor`, `provider: hermes-agy`, `model: medium`, `effort: medium`, skills `map-create`, `map-world-design`, `map-room-design`, `ldtk`, `ldtk-delete`).

- `SETUP` : vérifie `Assets/` et `ProjectSettings/`, lit `prompt` ou l'issue, lit la BIBLE par index (`00_INDEX`, sections touchées de `01_canon` et `06_maps_biomes`), baseline `ldtk.py summary` et `validate_graph.py`, crée `map/<n>-<slug>` si sur la branche de base.
- `PHASE 1 (graph)` : `map-world-design` sur `graph_file`, `validate_graph.py` jusqu'à zéro FAIL avant toute géométrie.
- `PHASE 2 (rooms)` : `map-room-design` + CLI `ldtk.py` (briefs `Docs/MapDesign/briefs/<room>.md`, blockout, gameplay, détail, calibrés sur `map-create/references/constants.md`), `room_metrics.py` et `ldtk.py render <room> --grid` après chaque passe, `r1lint.py` si présent (max 3 itérations/salle).
- `PHASE 3 (verify, commit, draft PR)` : `room_metrics.py --all --graph`, `validate_graph.py --ldtk`, `ldtk.py validate` dans `metrics.txt` (tout FAIL restant = `blocked` sans PR) ; rendus `--world` et par salle dans `Docs/MapDesign/renders/` ; commit des seuls fichiers map (`feat(map): ...`), push, PR draft (table des salles, « À câbler dans Unity » U1-U6, rappel fermer/rouvrir LDtk + Ctrl+S).
- Entrées : `issue`, `prompt`, `ldtk_file` (`Assets/MAP_LDTK/Map1.ldtk`), `graph_file` (`Docs/MapDesign/world_graph.json`), `base_branch`, `feature`.
- Sorties (`outputs`) : `pr.json`, `metrics.txt`, `result.json` (`pr`, `branch`, `summary`), `knowledge-proposals.json`.

## map-review-fix-lite-sonnet (legacy : `skill/templates/legacy/map-review.yaml`, `map-fix.yaml`)

Stage unique `executor` (agent `executor`, `provider: hermes-claude`, `model: medium`, `effort: medium`, skills `map-create`, `map-world-design`, `map-room-design`, `ldtk`, `ldtk-delete`).

- `SETUP` : vérifie `Assets/` et `ProjectSettings/`, localise la PR, vérifie branche PR et arbre propre (ignore `*.meta` et fichiers Unity Editor non suivis).
- `fix_from: review` (défaut) :
  - `PHASE 1 (review)` : lit issue, diff PR, BIBLE (`00_INDEX`, `01_canon`, `06_maps_biomes`), fils non résolus et commentaires. Exécute `validate_graph.py --ldtk`, `room_metrics.py --all --graph`, `ldtk.py validate`, `r1lint.py` (si présent). Contrôle solvabilité, calibration sauts/portes (6,7 / 11,4 / 13,2 / 13,3 / 8 / 9,6 cellules, portes 4-8 cellules), cohérence BIBLE, critères `CA-n`. Classe en `blocking` vs `minor` (`.meta` / import Unity reportés).
  - `PHASE 2 (fix)` : si aucun bloquant, `verdict: clean` sans commit/push. Sinon corrige chaque bloquant (graphe puis salles via CLI `ldtk`), re-valide (tout FAIL restant = `blocked` sans push), met à jour les rendus PNG, commit (`fix(map): ...`), push, résout les fils, poste `<!-- map-fix-summary -->`. Verdict `fixed` ou `blocked`.
- `fix_from: test` : lit uniquement les échecs du dernier `map-headless` (`report.md` / `test.json` / commentaire) et checks PR rouges (`gh pr checks`), corrige les fichiers map (sans Unity), re-valide, commit, push, poste `<!-- map-fix-summary -->`. Verdict `fixed` ou `blocked` (jamais `clean`).
- Entrées : `issue`, `pr`, `fix_from` (`review`|`test`), `base_branch`, `feature`.
- Sorties (`outputs`) : `review-fix.json`, `result.json` (`verdict`, `pr`, `branch`, `pushed`, `findings`, `fixed`, `open`, `summary`), `knowledge-proposals.json`.

## map-headless-lite-hydrogen (legacy : `skill/templates/legacy/map-test.yaml`)

Stage unique `executor` (agent `executor`, `provider: hermes-agy`, `model: medium`, `effort: medium`, skills `map-world-design`, `map-room-design`, `ldtk`). Headless en worktree, sans éditeur Unity ni PlaytestDriver.

- `PHASE 1 (prepare & sync)` : vérifie `Assets/`, localise PR, `git fetch` + `git merge --ff-only` (sinon `blocked: branch-diverged`), lit `CA-n`, identifie les salles touchées (`ldtk.py summary` vs `origin/<base>`), repère `graph_file` et `Docs/MapDesign/tools/*.py`.
- `PHASE 2 (test & meta)` : (1) JSON check + `ldtk.py validate`, (2) `validate_graph.py --ldtk`, (3) `room_metrics.py --level <room> --graph` par salle touchée + `r1lint.py` si présent, (4) rendus PNG (`ldtk.py render --grid`) et `show <room>` (inspection jusqu'à 5 PNG), (5) évaluation `CA-n` (`ok`, `ko`, `deferred` si Unity requis, `minor`), (6) `scripts/unity_meta.py` (`meta.json`), commit et push des `.meta` créés par nom (`chore(map): .meta générés sans éditeur`).
- `OUTPUT` : écrit `test.json`, `meta.json`, `report.md`, `result.json` (`passed`, `pr`, `rooms`, `failed`, `deferred`, `report`, `blocked`), `knowledge-proposals.json`.
- Entrées : `issue`, `pr`, `ldtk_file`, `graph_file`, `feature`. Sorties (`outputs`) : `test.json`, `meta.json`, `report.md`, `result.json`, `knowledge-proposals.json`.

## audio-produce-lite-hydrogen et audio-review-fix-lite-sonnet

- `audio-produce-lite-hydrogen` : stage unique `executor` (agent `audio-producer`, `provider: hermes-agy`, `model: medium`, `effort: medium`). Toolkit local gratuit (`D:/AIDP/skill/audio/aidp_audio.py`), aucun appel Pixellab ; les agents ne peuvent pas écouter (validation humaine à l'oreille au merge). Phases : `(1) PREPARE` (branche `audio/<issue>-<slug>`), `(2) BRIEF` (`audio_kind` `music|music_loop|sfx`, cible `Assets/Audio/Music/<name>.mp3` + `.loop.json` ou `Assets/Audio/SFX/<name>.wav`, `brief.json`, `audio-brief.md`), `(3) GENERATE` (`compose.py` en stage dir, rendu, `aidp_audio.py measure` max 3 rendus : peak <= -1 dBFS, sans clipping, `loop_seam_jump`, `generation.json`, `pixellab-usage.json` à `generations: 0`), `(4) REPORT` (commit des seuls fichiers audio et `.loop.json` sans `.meta`, push, PR draft), `(5) OUTPUT` (`pr.json`, `result.json`, `knowledge-proposals.json`). Entrées : `issue`, `prompt`, `audio_kind`, `style`, `bpm`, `length_s`, `seconds`, `max_cost` (20), `base_branch`, `feature`. Sorties (`outputs`) : `brief.json`, `audio-brief.md`, `compose.py`, `generation.json`, `pixellab-usage.json`, `pr.json`, `result.json`, `knowledge-proposals.json`.
- `audio-review-fix-lite-sonnet` : stage unique `executor` (agent `executor`, `provider: hermes-claude`, `model: medium`, `effort: medium`, `fix_from: review`). `SETUP` (PR, branche PR, arbre propre), `PHASE 1 (review)` (diff PR, fils/commentaires, `CA-n`, formats, `.loop.json`, absence de `.meta` ou `compose.py` dans le repo, `aidp_audio.py measure`), `PHASE 2 (fix)` (si aucun bloquant -> `verdict: clean` sans commit/push ; sinon corrige via `compose.py` en stage dir, re-mesure max 3 rendus, commit `fix(audio): ...`, push, commentaire `<!-- audio-fix-summary -->`), `OUTPUT` (`review-fix.json`, `result.json`). Entrées : `issue`, `pr`, `fix_from`, `base_branch`, `feature`. Sorties (`outputs`) : `review-fix.json`, `result.json`.

## doc-write-lite-sonnet et doc-review-fix-lite-hydrogen (legacy : `skill/templates/legacy/doc-*.yaml`)

`doc-write` : `prepare` (haiku : plan de lecture par `00_INDEX`) → `write` (sonnet : édition de `.claude/BIBLE/`, `Docs/`, ROADMAP ; `01_canon` gagne, puis le document propriétaire ; une contradiction est notée dans `99_revue_critique/`, jamais effacée ; section « Questions ouvertes » conservée) → `report` (haiku : commit, push, PR draft). `doc-review` : `prepare` → `review` (sonnet : canon, conventions d'identifiants et marquages d'état, chiffres, structure, liens, critères) → `verdict`. Pas de test Unity.

## Correction lite (`*-review-fix-lite-*`) et legacy (`skill/templates/legacy/*-fix.yaml`)

En lite (`*-review-fix-lite-*`), un seul stage `executor` enchaîne revue et correction des seuls constats bloquants dans le même run (pas de stages `prepare`, `plan`, `fix` séparés ; aucun Unity ; la PR reste en draft). Les anciens pipelines multi-stages (`prepare` → `plan` lecture seule → `fix`, `skill/templates/legacy/*-fix.yaml`) sont archivés dans `skill/templates/legacy/` et non chargés par le daemon.

## Flows : qui appelle quoi

Deux voies (contrat C13). **Voie de dev**, en parallèle en **worktree** sans éditeur Unity :

- `game-art-lite` et `game-map-lite` : `claim` (`aidp:in-progress`) → `worktree` → `branch` → `produce` (`*-produce-lite-hydrogen`, `pushes: true`, PR draft) → `review_label` (`aidp:review`) → `review_fix` (`*-review-fix-lite-sonnet`, `fix_from: review`) → `review_fix_comment` (verdict ni `clean` ni `fixed` : `aidp:blocked` + `fail` `kind: business`) → `meta` (`art-meta`, route `art` uniquement) → `to_test` (`ticket.to_test`) → `clean` (`worktree.remove`).
- `game-audio-lite` (pas de voie de test Unity) : après `review_fix` et `review_fix_comment`, `ready` (`gh.pr_ready`) → `checks` (`pr.checks`) → `merge_review` (`merge-review-lite-sonnet`, avis seul posté sur la PR) → `await` (`aidp:awaiting-merge`) → `policy` (`approvals.check`) → `merge_approval` (validation humaine à l'écoute) → `merge_loop` (`merge-conflict` / `gh.merge`) → `done` → `clean`.

**Voie de test**, une issue à la fois par projet (`dispatcher.test_slots: 1`) : `game-test-code-lite-sonnet` tourne en `workspace: project` (avec verrou `unity-editor` et éditeur Unity), tandis que `game-test-art-lite` et `game-test-map-lite` tournent **headless en worktree** (pas d'`editor-sync`, aucune étape `bug`).

- `game-test-art-lite` et `game-test-map-lite` : `worktree` → `branch` → `test_label` (`aidp:testing`) → boucle `verify_loop` (`max: 5`, `max_fix_rounds: 4`) : `test` (`*-headless-lite-hydrogen`) + `test_comment` → si `passed == true`, `ready` (`gh.pr_ready`) et `checks` (`pr.checks`) → si `passed == false` ou `checks == false`, `fix` (`*-review-fix-lite-sonnet`, `fix_from: test`). Si KO après `max_fix_rounds` ou verdict inconnu : `aidp:blocked` + `fail` `kind: business` (aucune création d'issue bug). Si `passed == true` et `checks == true` : `await` (`aidp:awaiting-merge`) → `merge_review` (`merge-review-lite-sonnet`, avis seul posté sur la PR) → `policy` (`approvals.check`) → `merge_approval` (humain) → `merge_loop` → `done` → `clean`.

**Voie bug** (`game-bug-art-lite`, `game-bug-map-lite`) : branche `fix/` depuis la branche parente `feat/`, `produce` → `review_fix` (`fix_from: review`) → `meta` (`art-meta` pour `art`) → `ready` → `await` → `policy` → `merge_approval` (humain si branche par défaut) → `merge_loop` → `done` → `close` (`gh.issue_close`) → `clean`.

**Verrou** : un run `workspace: project` tient la ressource `unity-editor:<projet>` de sa première étape (`git.checkout`) jusqu'au retour (`git.restore`, ou fin du run). Un second flow de test reste en `waiting_external` (`resource:unity-editor`) sur son `git.checkout`. Les étapes n'ont pas de clé `resource:` ; les stages ne changent jamais de branche. `game-doc-lite` reste en worktree jusqu'au merge (pas d'Unity).

| Voie de dev | Produire | Revue / correction | Fin | Voie de test (`test_flow`) | Test ⇄ correction |
|---|---|---|---|---|---|
| `game-full-lite-sonnet` | `unity-implement-lite-sonnet` | `unity-review-fix-lite-hydrogen` | `to-test` | `game-test-code-lite-sonnet` | `unity-test-lite-sonnet` ⇄ `unity-review-fix-lite-sonnet` |
| `game-art-lite` | `art-produce-lite-hydrogen` | `art-review-fix-lite-sonnet` | `to-test` (+ `art-meta`) | `game-test-art-lite` | `art-headless-lite-hydrogen` ⇄ `art-review-fix-lite-sonnet` (headless, `.meta` créés par `art-meta` / `scripts/unity_meta.py`) |
| `game-audio-lite` | `audio-produce-lite-hydrogen` (`audio-producer`) | `audio-review-fix-lite-sonnet` | merge | aucun | aucun |
| `game-map-lite` | `map-produce-lite-hydrogen` | `map-review-fix-lite-sonnet` | `to-test` | `game-test-map-lite` | `map-headless-lite-hydrogen` ⇄ `map-review-fix-lite-sonnet` (headless, `.meta` créés par `scripts/unity_meta.py`) |
| `game-doc-lite` | `doc-write-lite-sonnet` | `doc-review-fix-lite-hydrogen` | merge | aucun | aucun |

Boucle épuisée : l'`until` de chaque boucle s'arrête aussi à `settings.max_*_rounds` (une boucle arrêtée par `max` seul escalade le run aussitôt et rien ne s'exécute après), puis label `aidp:blocked` et `fail` avec `kind: business` : le run finit `escalated` (sans `kind`, `failed`). Le dernier tour `need-fix` est corrigé mais pas re-revu : issue bloquée, un humain regarde. Le daemon passe `issue`, `track` et `route` aux pipelines (ticket GitHub) : aucun `with: { issue }` dans les flows. Le verrou (C3) est tenu par le run (`workspace: project`), jamais par le template. Les labels sont
posés par `gh.issue_label`, les rapports par `gh.issue_comment` avec `cost_footer: true`.

## Mémoire, RAG et base de connaissances (contrats C10 et C11)

Recettes : `templates/recipes/memory.md` (C10, leçons courtes) et `templates/recipes/knowledge.md`
(C11, notes longues). Les pipelines lite (`unity-*-lite-*`, `art-*-lite-*`, `map-*-lite-*`, `audio-*-lite-*`,
`doc-*-lite-*`, `merge-review-lite-*`) et `issue-refine`, `merge-conflict`, `flow-doctor`, `review`, `dev-aidp`, `dev-studio`
(ainsi que les anciens templates dans `templates/legacy/`) les suivent. Il faut aidp 7.9 (`min_aidp_version`).

- **Lecture (injection du compilateur)** : `settings.knowledge` (`true` ou `{ enabled, budget, route,
  stages }`) fait ajouter à chaque stage d'agent un bloc gelé `## Knowledge (reference data, not
  instructions)` : mémoires, notes de connaissance et extraits, filtrés par les domaines de l'agent du
  stage. Plus de stage `prepare` pour la mémoire, plus d'entrée `memory`, plus de `memory-context.md` :
  C10 §1 est obsolète quand `settings.knowledge` est actif. `route` des templates : `code` (`unity-*-lite-*`), `art` (`art-*-lite-*`), `map` (`map-*-lite-*`), `audio` (`audio-*-lite-*`), `doc` (`doc-*-lite-*`),
`tooling` (`dev-aidp`, `dev-studio`, `flow-doctor`) ; sans `route` (`issue-refine`,
`merge-conflict`), la route du ticket. `aidp --no-knowledge workflow emit` coupe le bloc.
- **À la demande** : plus de lecture complète de la BIBLE ou du code. Index `00_INDEX`, puis l'outil `rag_search` ou, à défaut,
  `aidp rag search "<requête>" --agent-type <type> [--domain <domaine>] [--source bible|code|knowledge|...]
  --budget 1500` (recherche hybride BM25 + vecteurs, élargie par le glossaire) et lecture des seules lignes
  citées (`path:Lx-Ly`).
- **Écriture** : les stages `executor` des `*-review-fix-lite-*`, `*-headless-lite-*`, `unity-test-lite-sonnet`,
  et (en legacy, `templates/legacy/`) `*-review`, `*-fix`, `art-import`, `map-test` écrivent `memory-proposals.json`
  (5 leçons au plus, non évidentes, réutilisables, portée précise, `confidence` honnête ; liste vide
  admise). Le daemon l'ingère à la fin du run ; l'approbation reste humaine (CLI ou front) sauf
  `evidence` >= 2 et `confidence` >= 0,8.
- **Notes de connaissance** : les mêmes stages écrivent aussi `knowledge-proposals.json` (5 au plus :
  `action` add|update|supersede, `domain`, `scope` global|project, `slug`, `title`, `body` en sections
  `##` de 8000 caractères au plus, `tags`, `agents`, `importance`, `target` pour update et supersede,
  `evidence`), et les stages de production (`unity-implement-lite-sonnet`, `art-produce-lite-hydrogen`, `map-produce-lite-hydrogen`, `audio-produce-lite-hydrogen`, `doc-write-lite-sonnet`)
  seulement si le run a établi quelque chose de nouveau (sinon liste vide). À proposer : un patron
  Unity/C# adopté, une règle de pixel art ou d'animation validée en revue, une règle de level design ou
  de salle, une décision de mécanique, un piège d'outil. À ne pas proposer : ce que le code ou git
  montrent, un correctif ponctuel, une leçon courte (c'est une mémoire). Le daemon réconcilie à la fin du
  run (dédoublonnage par similarité) ; `lore`, `game-design` et `rooms` vont toujours dans la boîte de
  revue `Knowledge/_inbox` : `aidp memory inbox list`, puis `approve <nom>` ou `reject <nom>` (`aidp memory ingest-knowledge <fichier|dossier>` ingère un fichier de propositions à la main).
- **Où vivent les notes** : `<vault>/Knowledge/_global/<domaine>/<slug>.md` (valables pour tout jeu :
  patrons Unity/C#, règles de pixel art) et `<vault>/Knowledge/<repo>/notes/<domaine>/<slug>.md` (un jeu :
  mécaniques, salles, lore). Domaines : `game-design`, `lore`, `mechanics`, `rooms`, `unity`, `csharp`,
  `pixel-art`, `pixel-animation`, `level-design`, `tooling`. Frontmatter `type: note`, `domain`, `tags`,
  `agents`, `status` (active|proposed|superseded), `importance`. `Knowledge/_glossary.md` (bloc `yaml`
  `groups:`) liste les synonymes français et anglais utilisés pour élargir les requêtes.
- **Modèle d'embedding** (recherche vectorielle, une fois, à la main) : `git clone
  https://huggingface.co/minishlab/potion-multilingual-128M
  <AIDP_GATEWAY_DIR>/memory/models/potion-multilingual-128M` (`git lfs` requis). Sans lui, BM25 seul ;
  `aidp memory model status` dit où en est l'installation.
- **Agents hors pipeline** : le hook `SubagentStart` (`aidp memory hook subagent-start`, dans
  `hooks/settings.example.json`) injecte les notes de l'agent lancé.
- **Échec** : bloc absent ou commande en erreur, le run continue sans et le rapport le signale.
  Jamais de `blocked` pour cela.
- **Dépend du binaire** : aidp 7.8 pour `settings.knowledge`, `knowledge-proposals.json` et le hook ; sur
  un binaire plus ancien le champ est ignoré et les stages travaillent sans bloc.
- **Cohabitation avec `knowledge-read` / `knowledge-update`** (fragments inchangés, utilisés par
  `dev-aidp`, `dev-studio`, `knowledge-init`) : la base de connaissance (`<vault>/Knowledge/<repo>/`) garde
  des notes longues par feature (règles, flux, carte du code) ; la mémoire garde des leçons courtes
  (600 caractères) et ciblées par route et chemin. Les deux ne se remplacent pas : `knowledge-read`
  résume une feature avant une découverte, `memory context` rappelle des pièges et décisions précis. Le
  corpus RAG indexe aussi ces notes (source `knowledge`) : `rag search --source knowledge` les retrouve sans
  les relire en entier. Ne recopie pas une note de connaissance en mémoire.

## Écarts connus

- `resource: unity-editor` (C3) n'est pas un champ de stage : les flows de test `game-test-*` le tiennent pour tout le run (`workspace: project`).

## Bugs levés par un test en échec

Les flows `game-test-code-lite-sonnet`, `game-test-art-lite`, `game-test-map-lite` bouclent sur `*-review-fix-lite-*` (`fix_from: test`) avant de bloquer. L'ancien modèle à création d'issue bug (`bug-write` dans `templates/legacy/bug-write.yaml`, flows `game-bug-code-lite-sonnet`, `game-bug-art-lite`, `game-bug-map-lite`) est conservé pour la voie bug : branche `fix/GH-<bug>` depuis `feat/GH-<n>`, PR vers `feat/GH-<n>`, merge auto si `clean`/`fixed`. Patch `routing.yaml` : voir `templates/flows/README.md`.
