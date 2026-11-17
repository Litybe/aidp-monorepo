# Contrats partagés entre les lots P3, P4, P5 (gamedev)

Source de vérité pour les agents qui travaillent en parallèle. Le plan complet est
`D:\AIDP\src\aidp\docs\PLAN-GAMEDEV.md` (§3 à §6). Ne change pas un contrat sans le signaler dans
ton rapport : d'autres lots codent contre lui en même temps.

Projet Unity de référence : `D:\CLAUDE_UNITY\mixandjam-celestemovement` (PixelHood, dépôt GitHub
`Litybe/PixelHood`), Unity `6000.6.7f1` (`D:\Program Files\Hub\Edditor\6000.6.7f1\Editor\Unity.exe`),
`com.unity.inputsystem` 1.20.1, MCP Unity `com.unity.ai.assistant` 2.21.0-pre.2. L'éditeur est
**ouvert par l'utilisateur** sur ce projet : n'y touche pas (pas de batchmode sur ce dossier, pas de
changement de branche, pas d'écriture dans ce checkout).

## C1. Compile gate

- Code : package UPM `com.aidp.playtest` (dépôt `D:\AIDP\src\aidp-unity`), assembly Editor.
- Appel : par le MCP Unity (`Unity_RunCommand`) :
  `Aidp.Playtest.Editor.CompileGate.Request("<requestId>")` (retour immédiat), ou en déposant
  `<projet>/.aidp/compile/requests/<requestId>.json` (`{}`), pris par le pont fichier (C2).
- Étapes : `AssetDatabase.Refresh` → `CompilationPipeline.RequestScriptCompilation` → attente de fin
  → collecte des messages de compilation (`CompilationPipeline.assemblyCompilationFinished`).
- Résultat : `<projet>/.aidp/compile/results/<requestId>.json`
  ```json
  { "id": "...", "ok": true, "errors": [ { "file": "Assets/...cs", "line": 12, "column": 5, "message": "CS0103: ..." } ],
    "warnings": 3, "durationMs": 8400, "unityVersion": "6000.6.7f1", "finishedAt": "2026-11-06T16:00:00Z" }
  ```
- Lecture côté pipeline : attendre le fichier (timeout 180 s). MCP muet ou pas de fichier →
  l'étape sort `blocked: unity-mcp`. Le contrat d'usage est écrit dans `unity-verify.md` du skill.

## C2. Pont fichier et scénarios PlaytestDriver

- Scénario (données) : `Assets/Tests/Playtest/Scenarios/issue-<n>-ca<k>.json` (bibliothèque de
  non-régression) ; demande ponctuelle : `<projet>/.aidp/playtest/requests/<id>.json` (même schéma).
  ```json
  { "id": "issue-214-ca2", "scene": "Assets/Scenes/Level_1.unity", "timeoutMs": 10000,
    "setup": [ { "cmd": "teleport", "x": 12, "y": 3 }, { "cmd": "give", "ability": "dash" } ],
    "steps": [ { "hold": "rightArrow", "ms": 300 }, { "press": "x" }, { "wait": 400 }, { "capture": "after-dash" } ],
    "assert": [ "player.x > 17.5", { "expr": "player.grounded == true", "withinMs": 500 }, "player.hp == 3" ] }
  ```
  Steps : `hold` (touche, `ms`), `press`, `release`, `tap`, `wait` (ms), `capture` (nom). Touches =
  noms de `UnityEngine.InputSystem.Key` en camelCase ; manette `gamepad.<control>` en option.
  Asserts : `<sonde>.<champ> <op> <valeur>`, op `== != < <= > >=`, `~=` avec tolérance
  (`player.x ~= 17.5 ± 0.2`), forme objet avec `withinMs` (vrai au moins une fois dans le délai).
- Déclenchement : le pont (Editor) surveille `requests/` (FileSystemWatcher + traitement sur le
  thread principal, **pas de polling lourd**), entre en Play Mode, joue, sort ; ou par MCP :
  `Aidp.Playtest.Editor.PlaytestBridge.Run("<id>")`.
- Résultat : `<projet>/.aidp/playtest/results/<id>.json`
  ```json
  { "id": "...", "passed": false, "durationMs": 4200,
    "asserts": [ { "expr": "player.x > 17.5", "passed": false, "actual": 16.9, "message": "..." } ],
    "captures": [ ".aidp/playtest/results/<id>/after-dash.png" ], "gif": null,
    "log": [ "..." ], "error": null }
  ```
- Sondes (`IPlaytestProbe`, attribut `[PlaytestProbe("player")]`) et commandes
  (`IPlaytestCommand`, attribut `[PlaytestCommand("teleport")]`) : interfaces dans le package ; les
  implémentations propres au jeu (joueur, salle, capacités) vivent dans le jeu
  (`Assets/Scripts/Playtest/`).
- Runner PlayMode : un `[UnityTest]` paramétré par fichier de `Assets/Tests/Playtest/Scenarios/`.
- GIF : seulement si `D:\DevTools\ffmpeg\bin\ffmpeg.exe` existe ; sinon `"gif": null`.
- `.aidp/` est ignoré par git dans le projet (ligne à ajouter au `.gitignore` du jeu à l'intégration).

## C3. Verrou `unity-editor` et statut Unity (daemon)

- Une étape de flow peut porter `resource: unity-editor`. Ressource du daemon :
  `unity-editor:<clé du projet>` (un seul détenteur). Étape en attente : statut
  `waiting_external`, raison `resource:unity-editor`.
- `GET /api/unity/status` :
  ```json
  { "editor": { "running": true, "pid": 21156, "projectPath": "D:/CLAUDE_UNITY/mixandjam-celestemovement" },
    "lock": { "held": true, "holder": { "flowKey": "...", "ticketKey": "GH-214", "stepId": "implement", "since": "..." } },
    "lastCompile": { ...C1 résultat le plus récent ou null },
    "lastPlaytest": { "id": "...", "passed": true, "finishedAt": "..." } }
  ```
- `POST /api/unity/lock/release` (libère un verrou orphelin). Événement SSE `unity.lock_changed`.

## C4. Sorties de pipeline lues par les flows

- `unity-review`, `art-review`, `map-review`, `doc-review` : sortie `verdict` ∈ `done | need-fix`,
  `findings` (liste), rapport Markdown dans le dossier de stage.
- `unity-test`, `art-import`, `map-test` : sortie `passed` (booléen), `report`.
- `unity-implement`, `unity-fix`, `art-produce`, `map-produce`, `doc-write` : sortie `pr` (numéro),
  `branch`, `summary`.
- Le mécanisme exact (enveloppe de réponse, `outputs:` du template) est celui que lisent déjà les
  flows natifs (`steps.<id>.outputs.<champ>`) : vérifie-le dans le code avant d'écrire.

## C5. Ids de stage et politique de modèles

Ids de stage stables, utilisés par la politique de modèles (T5, config
`models: { <route>: { <stageId>: haiku|sonnet|opus } }`, appliquée à la compilation) :
`prepare`, `plan`, `implement`, `repro`, `review`, `verdict`, `fix`, `test`, `report`, `brief`,
`generate`, `generate_reference`, `generate_pixellab`, `animate`, `import`, `graph`, `rooms`, `write`. Routes : `code`, `art`, `map`, `doc`.

## C6. Usage Pixellab

Chaque stage art qui appelle Pixellab écrit dans son dossier de stage `pixellab-usage.json` :
```json
{ "balanceBefore": { ...réponse brute de get_balance }, "balanceAfter": { ... },
  "generations": 4, "jobs": [ "..." ], "recordedAt": "..." }
```
Le daemon (T4) agrège par run et par ticket, expose `GET /api/pixellab/balance` (dernier solde
connu + date) et applique la réserve `budget.pixellab.min_reserve` avant de lancer une route `art`.
Le daemon n'appelle jamais Pixellab lui-même (pas de secret côté daemon).

## C7. Coût par ticket

Clé = `origin.ref` des sessions de flow = clé du ticket (`GH-<n>`). Pied de rapport (T2) :
`Coût : 1,2 M tokens (in 0,3 M / out 0,1 M / cache 0,8 M), 4 % de la fenêtre 5 h`.

## C8. Test gate (EditMode / PlayMode) — ajouté après P3 code

- Code : package `com.aidp.playtest`, assembly Editor.
- Appel par MCP : `Aidp.Playtest.Editor.TestGate.Request("<requestId>", "EditMode" | "PlayMode")` (retour
  immédiat), ou fichier `<projet>/.aidp/test-results/requests/<requestId>-<mode>.json` (`{}`) pris par le pont.
- Exécution : `TestRunnerApi.Execute` avec le filtre du mode, `ICallbacks` qui écrit à `RunFinished`.
- Résultat : `<projet>/.aidp/test-results/<requestId>-<mode>.json`
  ```json
  { "id": "...", "mode": "EditMode", "total": 42, "passed": 41, "failed": 1, "skipped": 0, "durationMs": 9000,
    "failures": [ { "name": "Ns.Class.Test", "message": "...", "stack": "..." } ], "finishedAt": "..." }
  ```
  Aucune assembly de tests pour le mode : `total: 0` et `"note": "no-tests"`.
- Timeouts côté pipeline : 300 s EditMode, 600 s PlayMode (`templates/recipes/unity-verify.md` §2).

## C9. Sorties de step lues par les flows — ajouté après P3 code

Le dernier stage de chaque pipeline écrit `result.json` (objet plat, champs C4) dans son dossier de
stage et recopie ces valeurs dans `signals` de son enveloppe. Le daemon expose chaque clé de
`result.json` comme `steps.<id>.outputs.<clé>` (en plus des fichiers déjà exposés : `pr.json`,
`pr-body.md`, `findings.json`, `verify.json`). Attention : `steps.<id>.outputs.pr` = numéro de PR
issu de `result.json` ; le chemin de `pr.json` reste sous sa clé actuelle (à renommer
`pr_file` si collision). Statut `blocked` : raison dans `signals.blocked_reason`.

## C10. RAG et gestionnaire de mémoire (lot P6)

Base : SQLite (`rusqlite`, feature `bundled`, FTS5) dans `<AIDP_GATEWAY_DIR>/memory/memory.db`
(une base, colonne `project`). Recherche lexicale BM25 + expansion par le graphe graphify du projet
(`<projet>/graphify-out/graph.json` s'il existe) ; **pas d'embeddings en v1** (ils demanderaient le
téléchargement d'un modèle, décision de l'utilisateur à venir) : garder une interface `Retriever` qui
permettra d'ajouter un index vectoriel sans changer la CLI.

### Corpus (sources indexées, incrémental par hash)
`bible` (`<projet>/.claude/BIBLE/**.md`, par titre), `doc` (`<projet>/Docs/**.md`, `README.md`),
`code` (`Assets/**/*.cs` hors `Library/`, découpé par type et méthode ; identifiants camelCase /
snake_case éclatés dans une colonne de tokens), `run` (artefacts Markdown/JSON des runs du vault :
plans, revues, rapports de test, findings), `ticket` (miroirs `TODO/<repo>/GH-<n>.md`), `knowledge`
(notes de connaissance existantes d'aidp), `memory` (les mémoires actives).
Chunk : `{ id, project, source, path, line_start, line_end, title, text, hash, mtime, meta }`.
Tokenizer FTS5 : `unicode61 remove_diacritics 2` (français + anglais), index de préfixes.

### CLI (sortie `--format md|json`, `md` par défaut pour les agents)
- `aidp rag index [--project <clé|chemin>] [--source bible,doc,code,run,ticket,knowledge] [--full]`
  → JSON `{ indexed, updated, removed, durationMs }`.
- `aidp rag search "<requête>" [--project] [--source ...] [--path <glob>] [--k 20] [--budget 1500]`
  → md : extraits empaquetés sous le budget (tokens ≈ caractères / 4), chacun avec sa citation
  `path:Ldébut-Lfin` ; json : `[{ id, source, path, lines, score, text }]`. Dédoublonnage MMR.
- `aidp memory context --project <p> [--issue GH-<n>] [--route code|art|map|doc] [--stage <id>] [--budget 2000]`
  → bloc Markdown prêt à injecter : mémoires actives dont la portée correspond + meilleurs extraits RAG
  pour le texte de l'issue, sous le budget.
- `aidp memory add --kind <k> --title "…" --text "…" [--route] [--path <glob>]… [--tag]… [--ref issue:GH-12]… [--status proposed|active]`
- `aidp memory list [--status] [--kind] [--q]`, `show <id>`, `edit <id> …`, `approve <id>`, `archive <id>`,
  `merge <id> --into <id>`, `gc` (marque `stale`), `ingest <dossier|fichier>` (lit `memory-proposals.json`).

### Mémoire (objet)
```json
{ "id": "M-12", "project": "pixelhood", "kind": "lesson",
  "title": "Vitesse du Rigidbody2D en FixedUpdate", "text": "≤ 600 caractères, actionnable",
  "scope": { "route": "code", "paths": ["Assets/Scripts/Player/**"], "tags": ["physics"] },
  "refs": [ { "type": "issue", "id": "GH-214" }, { "type": "pr", "id": "231" } ],
  "confidence": 0.8, "evidence": 2, "status": "active", "supersedes": null,
  "createdAt": "…", "updatedAt": "…", "lastUsedAt": "…", "uses": 7 }
```
`kind` ∈ `decision | convention | lesson | gotcha | preference | fact` ;
`status` ∈ `proposed | active | stale | archived | superseded`.

### Cycle de vie
- Proposition (pipelines, humain, front) → `proposed`. Une proposition proche d'une mémoire existante
  (similarité BM25 au-dessus d'un seuil) incrémente `evidence` de celle-ci au lieu de créer un doublon.
- `proposed` → `active` : approbation humaine (CLI, front) ou automatique si `evidence ≥ 2` sur des
  issues différentes et `confidence ≥ 0.8`.
- `active` non utilisée depuis 60 jours → `stale` (liste de revue), jamais supprimée automatiquement.
- `supersedes` : une nouvelle décision remplace l'ancienne (l'ancienne passe `superseded`).
- Chaque injection par `memory context` met à jour `lastUsedAt` et `uses`.

### Propositions écrites par les pipelines
Les derniers stages de revue, correction et test écrivent dans leur dossier de stage
`memory-proposals.json` : `{ "proposals": [ { "kind", "title", "text", "scope", "refs", "confidence" } ] }`,
au plus 5, seulement des leçons non évidentes et réutilisables (pas de résumé de l'issue). Le daemon les
ingère à la fin du run (`memory ingest`).

### Lecture par les pipelines
Le stage `prepare` (ou le premier stage) lance `aidp memory context --project <p> --issue <n> --route <r>
--stage <id> --budget 2000` et passe le bloc aux stages suivants ; un stage qui a besoin de plus appelle
`aidp rag search` à la demande au lieu de lire la BIBLE ou le code en entier.

## C11. Routes HTTP consommées par aidp-studio (F1/F2)

Existantes : voir `D:\AIDP\src\aidp\docs\gateway-api.md`. En cours dans d'autres lots (noms à
utiliser tels quels ; le front gère un 404 comme « fonction pas encore disponible ») :
- P2 : `GET /api/tickets` gagne `labels[]`, `milestone {title, dueOn}`, `route` (`code|art|map|doc`),
  `githubNumber`, `url` ; `POST /api/tickets/sync?source=github`.
- P3 : `GET /api/unity/status` (C3), `POST /api/unity/lock/release`, SSE `unity.lock_changed`.
- P5 : `GET /api/usage?groupBy=ticket|model|stage|route|day`, `GET /api/tickets/:key/cost`,
  `GET /api/pixellab/balance`, `GET /api/cost/anomalies`.
- F1 (daemon) : `GET /api/runs/:id/files` → `[{ path, size, kind: md|json|png|gif|other, stage }]`,
  `GET /api/runs/:id/files/*path` (lecture seule, MIME correct, confiné au dossier du run) ;
  `GET /api/tickets` gagne `flowSummary { flowKey, status, phase, stepId, iteration, startedAt }` (null
  sans flow actif).
- F2 (daemon) : `GET`/`PUT /api/settings/routing|budget|models` (YAML ↔ JSON, validé par le daemon
  avant écriture de `routing.yaml` / `config.yaml` du dossier d'état du daemon, `400` avec la liste des erreurs).
- P6 (daemon) : `GET /api/memory?status=&kind=&q=`, `GET /api/memory/:id`, `POST /api/memory`,
  `PATCH /api/memory/:id`, `POST /api/memory/:id/approve|archive`, `POST /api/memory/:id/merge`
  (`{ into }`), `GET /api/rag/search?q=&source=&budget=`, `POST /api/rag/reindex`,
  SSE `memory.proposed`, `memory.changed`. Objet mémoire : C10.

## C12. Lancement manuel d'un run (front → daemon)

- `POST /api/tickets/:key/start` body `{ flow?: string, template?: string, track?: "standard"|"bug", force?: bool }`.
  `flow` (nouveau) : id d'un flow du catalogue (`game-code`…) qui remplace celui du routage ; `template` :
  pipeline seul à la place du flow ; `force: true` : lance même si le ticket est `blocked`/non prêt et
  même dispatcher en pause (lancement manuel). Réponse : celle d'aujourd'hui + `{ flowKey?, runId? }`.
- `POST /api/runs/start` (run sans ticket) body `{ project?: string, template: string, inputs?: object,
  track?: string }` → `202 { runId, sessionId? }` ; `400` template inconnu ou entrée invalide.
- Catalogues pour les listes déroulantes : `GET /api/catalog/flows`, `GET /api/catalog/templates`
  (inputs déclarés par template, pour construire le formulaire).

## C13. Deux voies : développement en worktree, test Unity en série (décision du 2026-11-08)

Remplace le « tout dans le checkout principal ». Toutes les étapes de dev tournent en worktree, en parallèle ;
le test Unity tourne dans le checkout principal, **une issue à la fois**.

### Flows (skill, `templates/flows/`)
- **Dev** : `game-code`, `game-art`, `game-map` (`workspace` par défaut = worktree) : claim, branche, produire,
  boucle revue ⇄ fix, puis **stop** : label `aidp:to-test`, phase du ticket `to-test`, `worktree.remove`, fin `done`
  du flow de dev. Branche et PR draft poussées. `game-doc` : inchangé en worktree, va jusqu'au merge (pas de Unity).
- **Test** : `game-test-code` (`unity-test` ⇄ `unity-fix fix_from: test`), `game-test-art` (`art-import` ⇄ `art-fix`),
  `game-test-map` (`map-test` ⇄ `map-fix`) : `workspace: project` : `git.checkout` branche de l'issue, label `testing`,
  boucle `max_test_rounds`, `gh.pr_ready`, label `awaiting-merge`, `git.restore`, gate `merge_approval`, `gh.merge`,
  label `done`. Boucle épuisée : label `blocked`, `fail` métier.
- `routing.yaml` : chaque entrée de `repos:` gagne `test_flow:` (`game-test-code|art|map`).

### Dispatcher (daemon)
- Label et état : `aidp:to-test` ↔ phase `to-test` du ticket (visible API, `phase: dev|to-test|testing`). Un humain peut
  poser le label pour envoyer une issue en test.
- Deux voies indépendantes : `dispatcher.slots` (dev, défaut 3) et `dispatcher.test_slots` (test, **1**, par projet).
  Une issue `to-test` part dans son `test_flow` quand la voie test est libre (la plus ancienne d'abord, promotion manuelle
  devant), jamais à la place d'une place de dev. Pause, budget et mode nuit s'appliquent aux deux voies.
- Une issue en voie de dev qui a déjà une PR ouverte reste en dev tant qu'elle n'est pas `to-test` (l'« adoption » ne
  doit plus court-circuiter un flow lancé avec `force`).

### Compile gate en worktree
Aucun éditeur n'est ouvert sur un worktree : les stages de dev (`implement`, `repro`, `fix` de revue) **ne lancent ni C1 ni C8**
quand `projectRoot` n'est pas le projet ouvert par l'éditeur ; `verification.compile = "deferred"`. La compilation et les
tests se font au test Unity, qui renvoie les erreurs en `unity-fix fix_from: test` dans le checkout principal.

## C14. Checkout de test Unity distinct (décision du 2026-11-08)

La voie de test n'utilise plus le checkout de travail de l'utilisateur mais un clone dédié sur SSD : `C:\UNITY_PROJECT`
(même dépôt `Litybe/PixelHood`, éditeur Unity ouvert dessus). Clé de config par projet : `test_checkout` (chemin absolu).
Les flows `game-test-*` (`git.checkout`, `git.restore`, verrou, pipelines, `projectRoot`, `.aidp/`) travaillent dans ce
chemin ; `git.checkout` fait d'abord `git fetch origin` (les branches viennent des worktrees de dev, poussées sur origin).
`GET /api/unity/status` détecte l'éditeur sur ce chemin. Sans `test_checkout`, repli sur le chemin du projet.
